//! App-thread output request rendezvous and the regular worker context pool/key.
use crate::display::WindowMode;
use crate::renderer_context::mode_zero::{ModeZeroWorkerKey, ModeZeroWorkerPool};
use crate::renderer_output::RendererOutput;
use crate::startup_targets::TitleAttachmentDesc;
use anyhow::Result;
use ash::vk::{self};
use std::cell::RefCell;
use std::sync::{Arc, Condvar, Mutex};

#[derive(Clone, Copy)]
pub(crate) struct OutputConfig {
    pub(crate) worker: std::thread::ThreadId,
    pub(crate) refresh_hz: u32,
    pub(crate) title_target_count: u32,
    pub(crate) attachment: TitleAttachmentDesc,
    pub(crate) secondary_enabled: bool,
    pub(crate) title_mode: [u32; 2],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AppOutputFacts {
    pub(crate) mode: WindowMode,
    pub(crate) extent: vk::Extent2D,
    pub(crate) format: vk::Format,
    pub(crate) color_space: vk::ColorSpaceKHR,
    pub(crate) title_mode: [u32; 2],
    pub(crate) title_target_count: u32,
    pub(crate) generation: u64,
}

pub(crate) type SharedOutput = Arc<Mutex<RendererOutput>>;

pub(crate) enum AppOutputRequest {
    Idle,
    Pending(std::thread::ThreadId),
    Complete(Result<(AppOutputFacts, SharedOutput)>),
    Cancelled,
}

pub(crate) static APP_OUTPUT_REQUEST: Mutex<AppOutputRequest> = Mutex::new(AppOutputRequest::Idle);

pub(crate) static APP_OUTPUT_READY: Condvar = Condvar::new();

#[derive(Clone, Copy)]
pub(crate) enum Request {
    Idle,
    Pending(OutputConfig),
    Working,
    Complete(Option<std::thread::ThreadId>),
    Cancelled,
}

pub(crate) static OUTPUT_REQUEST: Mutex<Request> = Mutex::new(Request::Idle);

pub(crate) static OUTPUT_READY: Condvar = Condvar::new();

pub(crate) static REGULAR_CONTEXT_POOL: Mutex<Option<ModeZeroWorkerPool>> = Mutex::new(None);

thread_local! {
    pub(crate) static REGULAR_CONTEXT_KEY: RefCell<Option<ModeZeroWorkerKey>> = const { RefCell::new(None) };
}
