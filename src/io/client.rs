use core::{fmt::Write as _, str::FromStr};

use embedded_io_async::{Read, Write};
use heapless::{FnvIndexMap, String};

use crate::{
    error::Result,
    message::{Extranonce, Request, Response},
    ClientState, ConfigureResult, Difficulty, Error, Extensions, Header, Job, Method,
    SubscribeResult,
};

pub struct Connection<C, const RX_BUF: usize = 2048, const TX_BUF: usize = 1024> {
    conn: C,
    rx_buf: [u8; RX_BUF],
    rx_len: usize, // Number of valid bytes in rx_buf
    next_id: i64,
    pending_requests: FnvIndexMap<i64, Method, 16>,
}

impl<C, const RX_BUF: usize, const TX_BUF: usize> Connection<C, RX_BUF, TX_BUF>
where
    C: Read + Write,
{
    pub fn new(conn: C) -> Self {
        Self {
            conn,
            rx_buf: [0u8; RX_BUF],
            rx_len: 0,
            next_id: 1,
            pending_requests: FnvIndexMap::new(),
        }
    }

    pub fn into_inner(self) -> C {
        self.conn
    }

    // TODO: add timeout
    async fn send_request<P: serde::Serialize>(
        &mut self,
        method: Method,
        params: P,
    ) -> Result<i64, C::Error> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);

        let mut buf = [0u8; TX_BUF];
        let request = Request::new(method, params, Some(id));
        let bytes = serde_json_core::to_slice(&request, &mut buf[..TX_BUF - 1])
            .map_err(|_| Error::BufferTooSmall)?;

        // Track the request
        self.pending_requests.insert(id, method).ok();

        buf[bytes] = b'\n';
        let data = &buf[..bytes + 1];
        self.conn.write_all(data).await?;
        self.conn.flush().await?;

        info!("Sent request: {} (id={})", method, id);

        Ok(id)
    }

    async fn read_line(&mut self) -> Result<String<1584>, C::Error> {
        loop {
            // Check if we have a newline in the buffer
            if let Some(newline_pos) = self.rx_buf[..self.rx_len].iter().position(|&b| b == b'\n') {
                // Extract line into string
                let line_bytes = &self.rx_buf[..newline_pos];
                let line = core::str::from_utf8(line_bytes)
                    .map_err(|_| Error::InvalidUtf8)?
                    .try_into()
                    .map_err(|_| Error::BufferTooSmall)?;

                // Remove the consumed bytes (including newline) using copy_within
                let consumed = newline_pos + 1;
                self.rx_buf.copy_within(consumed..self.rx_len, 0);
                self.rx_len -= consumed;

                return Ok(line);
            }

            // Need more data
            if self.rx_len == RX_BUF {
                return Err(Error::BufferTooSmall);
            }

            // Read more data directly into the buffer
            let n = self.conn.read(&mut self.rx_buf[self.rx_len..]).await?;
            if n == 0 {
                info!("socket closed with 0 length receive");
                return Err(Error::UnexpectedResponse);
            }
            self.rx_len += n;
        }
    }

    async fn receive(&mut self) -> Result<Response, C::Error> {
        let line = self.read_line().await?;
        let resp = crate::message::Response::parse(line.as_str(), |id| {
            self.pending_requests.swap_remove(&id)
        })
        .map_err(|_| Error::InvalidResponse);

        if resp.is_err() {
            error!("error parsing line {:?}", line);
        }

        Ok(resp?)
    }
}

pub struct Client<C, const RX_BUF: usize = 2048, const TX_BUF: usize = 1024> {
    conn: Connection<C, RX_BUF, TX_BUF>,
    state: ClientState,
    username: Option<String<128>>,
    extranonce1: Extranonce,
    extranonce2_size: usize,
    current_job: Option<Job>,
    difficulty: Option<Difficulty>,
    version_mask: Option<u32>,
    pending_shares: FnvIndexMap<i64, (), 16>,
}

impl<C, const RX_BUF: usize, const TX_BUF: usize> Client<C, RX_BUF, TX_BUF>
where
    C: Read + Write,
{
    pub fn new(conn: C) -> Self {
        Self {
            conn: Connection::new(conn),
            state: ClientState::Unbound,
            username: None,
            extranonce1: Default::default(),
            extranonce2_size: 0,
            current_job: None,
            difficulty: None,
            version_mask: None,
            pending_shares: FnvIndexMap::new(),
        }
    }

    pub fn state(&self) -> ClientState {
        self.state
    }

    pub fn current_job(&self) -> Option<&Job> {
        self.current_job.as_ref()
    }

    pub fn difficulty(&self) -> Option<Difficulty> {
        self.difficulty
    }

    pub fn version_mask(&self) -> Option<u32> {
        self.version_mask
    }

    pub async fn configure(
        &mut self,
        extensions: &Extensions,
    ) -> Result<ConfigureResult, C::Error> {
        if self.state != ClientState::Unbound {
            return Err(Error::InvalidState);
        }

        let params = [extensions];
        self.conn.send_request(Method::Configure, params).await?;

        loop {
            match self.conn.receive().await? {
                Response::Configure {
                    version_rolling,
                    version_rolling_mask,
                    minimum_difficulty,
                } => {
                    self.state = ClientState::Configured;

                    let configure_result = ConfigureResult {
                        version_rolling,
                        version_rolling_mask,
                        minimum_difficulty,
                    };

                    if version_rolling_mask.is_some() {
                        info!("version mask exists {:?}", version_rolling_mask);
                        self.version_mask = version_rolling_mask;
                    }

                    self.state = ClientState::Configured;
                    info!("configured with pool");

                    return Ok(configure_result);
                }
                resp => {
                    self.handle_response(resp).await?;
                }
            }
        }
    }

    pub async fn subscribe(
        &mut self,
        user_agent: &str,
        extranonce1: Option<&str>,
    ) -> Result<SubscribeResult, C::Error> {
        if self.state != ClientState::Unbound && self.state != ClientState::Configured {
            return Err(Error::InvalidState);
        }

        if let Some(en1) = extranonce1 {
            self.conn
                .send_request(Method::Subscribe, &[user_agent, en1])
                .await?;
        } else {
            self.conn
                .send_request(Method::Subscribe, &[user_agent])
                .await?;
        };

        loop {
            match self.conn.receive().await? {
                Response::Subscribe {
                    subscription_id,
                    extranonce1,
                    extranonce2_size,
                } => {
                    self.extranonce1 = extranonce1.clone();
                    self.extranonce2_size = extranonce2_size;
                    self.state = ClientState::Subscribed;

                    info!("Subscribed to pool");
                    return Ok(SubscribeResult {
                        subscription_id,
                        extranonce1,
                        extranonce2_size,
                    });
                }
                resp => {
                    self.handle_response(resp).await?;
                }
            }
        }
    }

    pub async fn authorize(
        &mut self,
        username: &str,
        password: Option<&str>,
    ) -> Result<bool, C::Error> {
        if self.state != ClientState::Subscribed {
            return Err(Error::InvalidState);
        }

        let username = String::from_str(username).map_err(|_| Error::BufferTooSmall)?;
        self.username = Some(username.clone());

        if let Some(password) = password {
            self.conn
                .send_request(Method::Authorize, &[username.as_str(), password])
                .await?;
        } else {
            self.conn
                .send_request(Method::Authorize, &[username.as_str()])
                .await?;
        };

        loop {
            match self.conn.receive().await? {
                Response::Authorize { authorized } => {
                    if authorized {
                        self.state = ClientState::Authorized;
                        info!("Authorized with pool");
                    } else {
                        error!("Authorization failed");
                    }

                    return Ok(authorized);
                }
                resp => {
                    self.handle_response(resp).await?;
                }
            }
        }
    }

    pub async fn submit_share(
        &mut self,
        job_id: &str,
        extranonce2: &[u8],
        ntime: u32,
        nonce: u32,
        version: Option<u32>,
    ) -> Result<i64, C::Error> {
        if self.state != ClientState::Authorized {
            return Err(Error::InvalidState);
        }

        let mut extranonce2_hex = String::<32>::new();
        for &byte in extranonce2 {
            write!(&mut extranonce2_hex, "{:02x}", byte).map_err(|_| Error::BufferTooSmall)?;
        }

        let mut ntime_hex = String::<16>::new();
        write!(&mut ntime_hex, "{:08x}", ntime).map_err(|_| Error::BufferTooSmall)?;

        let mut nonce_hex = String::<16>::new();
        write!(&mut nonce_hex, "{:08x}", nonce).map_err(|_| Error::BufferTooSmall)?;

        let mut version_hex = String::<16>::new();

        let params = if let Some(ver) = version {
            let ver = self.version_mask().map(|mask| ver & mask).unwrap_or(ver);

            write!(&mut version_hex, "{:08x}", ver).map_err(|_| Error::BufferTooSmall)?;

            &[
                self.username.as_deref().unwrap(),
                job_id,
                extranonce2_hex.as_str(),
                ntime_hex.as_str(),
                nonce_hex.as_str(),
                version_hex.as_str(),
            ][..]
        } else {
            &[
                self.username.as_deref().unwrap(),
                job_id,
                extranonce2_hex.as_str(),
                ntime_hex.as_str(),
                nonce_hex.as_str(),
            ][..]
        };

        let id = self.conn.send_request(Method::Submit, params).await?;
        self.pending_shares.insert(id, ()).ok();
        Ok(id)
    }

    pub async fn suggest_difficulty(&mut self, difficulty: f64) -> Result<(), C::Error> {
        self.conn
            .send_request(Method::SuggestDifficulty, [difficulty])
            .await?;

        loop {
            match self.conn.receive().await? {
                resp @ Response::SetDifficulty { .. } => {
                    self.handle_response(resp).await?;
                    return Ok(());
                }
                resp => {
                    self.handle_response(resp).await?;
                }
            }
        }
    }

    pub async fn poll(&mut self) -> Result<Option<Response>, C::Error> {
        let msg = self.conn.receive().await?;

        self.handle_response(msg).await
    }

    async fn handle_response(&mut self, resp: Response) -> Result<Option<Response>, C::Error> {
        match resp {
            Response::Notify(job) => {
                let clean = job.clean_jobs;

                self.current_job = Some(job.clone());

                if clean {
                    self.pending_shares.clear();
                }

                info!("New job received {:?}", &job);

                Ok(Some(Response::Notify(job)))
            }

            Response::SetDifficulty { difficulty } => {
                self.difficulty = Some(difficulty as _);
                info!("Difficulty set to {}", difficulty);
                Ok(Some(resp))
            }

            Response::Submit { accepted: _ } => Ok(Some(resp)),

            Response::SetVersionMask { mask } => {
                self.version_mask = Some(mask);
                info!("Version mask set to 0x{:08x}", mask);
                Ok(Some(resp))
            }

            Response::SetExtranonce {
                extranonce1,
                extranonce2_size,
            } => {
                self.extranonce1 = extranonce1.clone();
                self.extranonce2_size = extranonce2_size;

                info!("Extranonce updated");
                Ok(Some(Response::SetExtranonce {
                    extranonce1,
                    extranonce2_size,
                }))
            }
            r => Ok(None),
        }
    }

    pub async fn build_header(
        &self,
        extranonce2: &[u8],
        version: Option<u32>,
        ntime: Option<u32>,
    ) -> Result<Header, C::Error> {
        let job = self.current_job.as_ref().ok_or(Error::InvalidState)?;

        Header::from_job(job, &self.extranonce1, extranonce2, version, ntime)
            .map_err(|_| Error::InvalidState)
    }
}
