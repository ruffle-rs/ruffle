//! The Secure Real-Time Media Flow Protocol (RFC 7016), with the profile
//! Flash Player uses to talk to servers and to other players (RFC 7425).
//!
//! Nothing here touches a socket or a clock: the caller hands in the
//! datagrams it receives and the current time, and takes out the datagrams
//! to send and the events that follow.

pub mod amf0;
pub mod connection;
pub mod crypto;
pub mod group;
pub mod session;
pub mod util;

pub use connection::{Config, Connection, Event, Random, RandomError};
pub use group::GroupId;

/// A point in time, in milliseconds since an arbitrary epoch chosen by the caller.
pub type Millis = u64;
