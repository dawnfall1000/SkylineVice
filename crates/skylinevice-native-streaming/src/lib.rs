//! Native archive I/O for streaming owners.
//!
//! On Windows, create an [IocpReader] with request and byte limits, call
//! [IocpReader::open] off the frame path, and retain the resulting [Archive].
//! [IocpReader::read_into] takes ownership of a destination and returns a
//! [RequestId]. [IocpReader::poll] returns independent completions and restores
//! ownership of each destination. A synchronous caller can use
//! [IocpReader::wait_completion] to wait for an outstanding read.
//! A consumer that requires FIFO publication
//! can sequence the returned IDs independently of I/O completion order.

#[cfg(windows)]
mod iocp;
#[cfg(windows)]
pub use iocp::{
    Archive, IocpReader, Limits, ReadCompletion, ReadDestination, ReadOutcome, RequestId, Shutdown,
    SubmitError,
};
