//! The two ends of the channel: a TCP connection on the loopback address, with one line of
//! JSON for each message.

use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::marker::PhantomData;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::Serialize;

use super::{ToEditor, ToGame, CHANNEL_VERSION, EDITOR_CHANNEL};

/// How long a game tries to reach the editor.
const CONNECT_TIME: Duration = Duration::from_secs(10);

/// How long a link that is dropped waits for its thread to close the connection. The thread
/// does so at once, since no more can come.
const CLOSE_WAIT: Duration = Duration::from_millis(250);

/// What [`Link::receive`] found.
#[derive(Debug, PartialEq)]
pub enum Received<T> {
    /// The next message.
    Message(T),
    /// No message came in the time.
    Nothing,
    /// The other end closed the channel, and every message before has been received.
    Closed,
}

/// One end of the channel: sends messages of the type `Out` and receives those of `In`.
///
/// A thread of its own reads the messages as they come, so receiving never waits longer than
/// asked. A line that is not a message of `In` is written to the log and skipped. Dropping the
/// link closes the channel, and waits until the thread has closed its end too, for at most a
/// quarter of a second.
pub struct Link<Out, In> {
    writer: BufWriter<TcpStream>,
    incoming: mpsc::Receiver<In>,
    sends: PhantomData<fn(Out)>,
}

impl<Out: Serialize, In: DeserializeOwned + Send + 'static> Link<Out, In> {
    /// A link over a connected stream.
    fn over(stream: TcpStream) -> io::Result<Self> {
        stream.set_nonblocking(false)?;
        // Messages are small and each one counts at once.
        stream.set_nodelay(true)?;
        let reader = stream.try_clone()?;
        let (sender, incoming) = mpsc::channel();
        std::thread::Builder::new()
            .name("editor channel".to_owned())
            .spawn(move || read_messages(reader, &sender))?;
        Ok(Self {
            writer: BufWriter::new(stream),
            incoming,
            sends: PhantomData,
        })
    }

    /// Sends `message`.
    ///
    /// # Errors
    ///
    /// When the channel is closed.
    pub fn send(&mut self, message: &Out) -> io::Result<()> {
        serde_json::to_writer(&mut self.writer, message)?;
        self.writer.write_all(b"\n")?;
        self.writer.flush()
    }

    /// The next message, waiting for it at most `wait`.
    pub fn receive(&self, wait: Duration) -> Received<In> {
        match self.incoming.recv_timeout(wait) {
            Ok(message) => Received::Message(message),
            Err(mpsc::RecvTimeoutError::Timeout) => Received::Nothing,
            Err(mpsc::RecvTimeoutError::Disconnected) => Received::Closed,
        }
    }

    /// The next message, if one has come, without waiting.
    pub fn try_receive(&self) -> Received<In> {
        match self.incoming.try_recv() {
            Ok(message) => Received::Message(message),
            Err(mpsc::TryRecvError::Empty) => Received::Nothing,
            Err(mpsc::TryRecvError::Disconnected) => Received::Closed,
        }
    }
}

impl<Out, In> Drop for Link<Out, In> {
    /// Closes the channel for both ends, also for the thread that reads it.
    fn drop(&mut self) {
        let _ = self.writer.get_ref().shutdown(Shutdown::Both);
        // The thread closes the stream before its end of `incoming`.
        let until = Instant::now() + CLOSE_WAIT;
        let left = || until.saturating_duration_since(Instant::now());
        while self.incoming.recv_timeout(left()).is_ok() {}
    }
}

/// Reads one message from each line of `stream` until it closes.
fn read_messages<In: DeserializeOwned>(stream: TcpStream, sender: &mpsc::Sender<In>) {
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else {
            return;
        };
        match serde_json::from_str(&line) {
            Ok(message) => {
                if sender.send(message).is_err() {
                    return;
                }
            }
            Err(error) => log::warn!("Not a message of the editor's channel ({error}): {line}"),
        }
    }
}

impl Link<ToEditor, ToGame> {
    /// The game's end: connects to the editor at the address of `variable`, the value of
    /// [`EDITOR_CHANNEL`], and says [`ToEditor::Hello`] with its key.
    ///
    /// # Errors
    ///
    /// When the value is not an address and a key, or the editor cannot be reached.
    pub fn connect(variable: &str) -> io::Result<Self> {
        let invalid = |what: &str| {
            let message = format!("{EDITOR_CHANNEL} is not `<address> <key>`: {what}");
            io::Error::new(io::ErrorKind::InvalidInput, message)
        };
        let (address, key) = split(variable).ok_or(invalid(variable))?;
        let address: SocketAddr = address.parse().map_err(|_| invalid(address))?;
        let stream = TcpStream::connect_timeout(&address, CONNECT_TIME)?;
        let mut link = Self::over(stream)?;
        link.send(&ToEditor::Hello {
            version: CHANNEL_VERSION,
            key: key.trim().to_owned(),
        })?;
        Ok(link)
    }
}

/// The address and the key of a value of [`EDITOR_CHANNEL`].
pub(super) fn split(variable: &str) -> Option<(&str, &str)> {
    variable.trim().split_once(' ')
}

/// The editor's end before the game has connected: a listener on a free port of the loopback
/// address, and a key that only the game that the editor starts knows.
pub struct GameListener {
    listener: TcpListener,
    pub(super) key: String,
    /// The service that receives IOSurfaces of the game, once they were offered.
    #[cfg(target_os = "macos")]
    pub(super) surfaces: Option<super::surface_frames::SurfaceService>,
    #[cfg(target_os = "linux")]
    pub(super) vulkan: Option<super::vulkan_frames::Service>,
    #[cfg(target_os = "linux")]
    pub(super) expected_pid: Option<u32>,
}

impl GameListener {
    /// Listens on a free port of the loopback address, with a new random key.
    ///
    /// # Errors
    ///
    /// When no port can be had.
    pub fn open() -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let key = uuid::Uuid::new_v4().simple().to_string();
        Ok(Self {
            listener,
            key,
            #[cfg(target_os = "macos")]
            surfaces: None,
            #[cfg(target_os = "linux")]
            vulkan: None,
            #[cfg(target_os = "linux")]
            expected_pid: None,
        })
    }

    /// Identifies the directly spawned game whose Unix peer credentials must match.
    pub fn expect_process(&mut self, pid: u32) {
        #[cfg(target_os = "linux")]
        {
            self.expected_pid = Some(pid);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = pid;
    }

    /// Closes the per-Play descriptor listener, including pending unannounced transfers.
    pub fn close_shared(&mut self) {
        #[cfg(target_os = "linux")]
        {
            self.vulkan = None;
        }
    }

    /// The value of [`EDITOR_CHANNEL`] for the game.
    ///
    /// # Errors
    ///
    /// When the system does not say the address of the listener.
    pub fn variable(&self) -> io::Result<String> {
        Ok(format!("{} {}", self.listener.local_addr()?, self.key))
    }

    /// The link to a game that has connected, if one has; never waits. Its first message
    /// is to be checked with [`GameListener::check_hello`].
    ///
    /// # Errors
    ///
    /// When the listener fails.
    pub fn accept(&self) -> io::Result<Option<Link<ToGame, ToEditor>>> {
        match self.listener.accept() {
            Ok((stream, _)) => Link::over(stream).map(Some),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Checks the first message of a game: [`ToEditor::Hello`] with this key and this
    /// version of the channel. The error says what is wrong, for the user.
    ///
    /// # Errors
    ///
    /// When the message is another one, the key is not this one, or the version is another.
    pub fn check_hello(&self, message: &ToEditor) -> Result<(), String> {
        let ToEditor::Hello { version, key } = message else {
            return Err(format!("The game did not say hello first: {message:?}"));
        };
        if *key != self.key {
            return Err("A program that the editor did not start connected".to_owned());
        }
        if *version != CHANNEL_VERSION {
            return Err(format!(
                "The game speaks version {version} of the editor's channel, the editor \
                 version {CHANNEL_VERSION}: build the game with this version of the engine"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::connected;
    use super::*;

    /// Whoever drops a link has no descriptor of it left .
    #[test]
    fn req_editor_291_a_dropped_link_waits_until_its_thread_has_closed_the_stream() {
        let (mut editor, _game) = connected();
        let (sender, incoming) = mpsc::channel();
        editor.incoming = incoming;
        let time = Duration::from_millis(60);
        let start = Instant::now();
        let reader = std::thread::spawn(move || {
            std::thread::sleep(time);
            drop(sender);
        });
        drop(editor);
        let took = start.elapsed();
        assert!(took >= time && took < CLOSE_WAIT * 4, "{took:?}");
        reader.join().expect("the thread ends");
    }

    /// Dropping a link does not take the time that it waits at most.
    #[test]
    fn req_editor_291_a_dropped_link_is_closed_at_once() {
        let links: Vec<_> = (0..20).map(|_| connected()).collect();
        let start = Instant::now();
        drop(links);
        let took = start.elapsed();
        assert!(took < CLOSE_WAIT * 10, "{took:?}");
    }
}
