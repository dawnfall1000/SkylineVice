use crate::{
    vk_device::with_startup_device,
    vk_buffers::OwnedBuffer,
    startup_guard_log::effect_bridge_result,
    startup_output::skylinevice_startup_particle_effects_native,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex, atomic::Ordering};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REJECT: u32 = 2;
const NULL: u32 = 3;
const STOCK_NULL_TRAP: u32 = 4;
const SHIFT: usize = 0x10000;
static CONSTRUCTOR_CALLER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row188189Row188189Anchor15"));
static TEMPLATE_CALLER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ResourcesTemplateCaller"));
static SHELL_CALLER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row181FrameRecordRow181FrameRecordsAnchor5")
    });
static SHELL_PARENT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ResourcesShellParent"));
static TEMPLATE_OWNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ResourcesTemplateOwner"));
static ROTATING_OWNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ResourcesRotatingOwner"));
static NESTED_CALLER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row189ResourcesRow189ResourcesAnchor83")
    });
static NESTED_TEMPLATE_CALLER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ResourcesNestedTemplateCaller"));
static TAIL_SHELL_PARENT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row188189Row188189Anchor17"));
static TAIL_CONSTRUCTOR_PARENT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row189ResourcesTailConstructorParent")
    });
static NESTED_TEMPLATE_OWNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ResourcesNestedTemplateOwner"));
static TAIL_SHELL_OWNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ResourcesTailShellOwner"));
static TEMPLATE_ROOT: std::sync::LazyLock<[usize; 3]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("Row189ResourcesRoot"),
        sv_core::sym!("Row189ResourcesRoot2"),
        sv_core::sym!("Row189ResourcesRoot3"),
    ]
});
static TEMPLATE_VIEWS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ResourcesInline"));
static ROTATING_ROOTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("ConstructRetailRootChildPairThroughFactory")
    });

#[derive(Clone, Copy)]
struct Pair {
    root: usize,
    view: usize,
    retire: usize,
    cells: [usize; 2],
    stride: usize,
}

static PAIRS: std::sync::LazyLock<[Pair; 4]> = std::sync::LazyLock::new(|| {
    [
        Pair {
            root: sv_core::sym!("Row189ResourcesRoot4"),
            view: sv_core::sym!("Row189ResourcesView"),
            retire: sv_core::sym!("Row189ResourcesRetirementAnchor45"),
            cells: [
                sv_core::sym!("Row189ResourcesGlobal0E774B08"),
                sv_core::sym!("Row189ResourcesGlobal0E774B10"),
            ],
            stride: 0xc,
        },
        Pair {
            root: sv_core::sym!("Row189ResourcesRoot5"),
            view: sv_core::sym!("Row189ResourcesView2"),
            retire: sv_core::sym!("Row189ResourcesRetirementAnchor46"),
            cells: [
                sv_core::sym!("Row189ResourcesGlobal0E774B18"),
                sv_core::sym!("Row189ResourcesGlobal0E774B20"),
            ],
            stride: 0xa4,
        },
        Pair {
            root: sv_core::sym!("Row189ResourcesRoot6"),
            view: sv_core::sym!("Row189ResourcesView3"),
            retire: sv_core::sym!("Row189ResourcesRetirementAnchor47"),
            cells: [
                sv_core::sym!("Row189ResourcesGlobal0E77CC00"),
                sv_core::sym!("Row189ResourcesGlobal0E77CC10"),
            ],
            stride: 8,
        },
        Pair {
            root: sv_core::sym!("Row189ResourcesRoot7"),
            view: sv_core::sym!("Row189ResourcesView4"),
            retire: sv_core::sym!("Row189ResourcesRetirementAnchor48"),
            cells: [
                sv_core::sym!("Row189ResourcesGlobal0E77CC08"),
                sv_core::sym!("Row189ResourcesGlobal0E77CC18"),
            ],
            stride: 8,
        },
    ]
});

#[derive(Clone, Copy)]
enum Binding {
    Structured,
    R32Uint,
    R32Sint,
    R32Float,
    // ELF 014CA369 tests the 0x27 class and selects AGC 5 (R8_UINT),
    // describing the entire byte span. The 0x90 producers also carry bit 4.
    Raw,
}

impl Binding {
    fn format(self) -> Option<(vk::Format, usize)> {
        match self {
            Self::Structured => None,
            Self::R32Uint => Some((vk::Format::R32_UINT, 4)),
            Self::R32Sint => Some((vk::Format::R32_SINT, 4)),
            Self::R32Float => Some((vk::Format::R32_SFLOAT, 4)),
            Self::Raw => Some((vk::Format::R8_UINT, 1)),
        }
    }
}

struct Recipe {
    sites: Pair,
    count: usize,
    flags: u32,
    format: [usize; 2],
    initialized: bool,
    binding: Binding,
}

const fn recipe(
    cuts: [usize; 3],
    cells: [usize; 2],
    shape: [usize; 2],
    flags: u32,
    format: [usize; 2],
    initialized: bool,
    binding: Binding,
) -> Recipe {
    Recipe {
        sites: Pair {
            root: cuts[0],
            view: cuts[1],
            retire: cuts[2],
            cells,
            stride: shape[1],
        },
        count: shape[0],
        flags,
        format,
        initialized,
        binding,
    }
}

// 014CA42C consumes the retail format table entries 14/15/16 with 0204
// routing for FF/2A, FF/2B and FF/29 respectively. The 2D and buffer
// format witnesses are 09E8DF00 and the pinned AGC format decoder.
use Binding::{R32Float, R32Sint, R32Uint, Raw, Structured};
const NESTED_COUNT: usize = 14;
static NESTED: std::sync::LazyLock<[Recipe; NESTED_COUNT]> = std::sync::LazyLock::new(|| {
    [
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot12"),
                sv_core::sym!("Row189ResourcesView5"),
                sv_core::sym!("Row189ResourcesRetirementAnchor56"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E774B28"),
                sv_core::sym!("Row189ResourcesGlobal0E774B38"),
            ],
            [0x200, 4],
            0x188,
            [0xff, 0x2a],
            true,
            R32Uint,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot13"),
                sv_core::sym!("Row189ResourcesView6"),
                sv_core::sym!("Row189ResourcesRetirementAnchor57"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E774B30"),
                sv_core::sym!("Row189ResourcesGlobal0E774B40"),
            ],
            [0x200, 4],
            0x188,
            [0xff, 0x2a],
            true,
            R32Uint,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot14"),
                sv_core::sym!("Row189ResourcesView7"),
                sv_core::sym!("Row189ResourcesRetirementAnchor58"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E774B48"),
                sv_core::sym!("Row189ResourcesGlobal0E774B50"),
            ],
            [0x200, 4],
            0x88,
            [0xff, 0x2b],
            true,
            R32Sint,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot15"),
                sv_core::sym!("Row189ResourcesView8"),
                sv_core::sym!("Row189ResourcesRetirementAnchor59"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77CC20"),
                sv_core::sym!("Row189ResourcesGlobal0E77CC28"),
            ],
            [0x200, 4],
            0x88,
            [0xff, 0x2a],
            true,
            R32Uint,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot16"),
                sv_core::sym!("Row189ResourcesView9"),
                sv_core::sym!("Row189ResourcesRetirementAnchor60"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E774B58"),
                sv_core::sym!("Row189ResourcesGlobal0E774B60"),
            ],
            [0x200, 0xc],
            0x88,
            [0x2d, 0],
            true,
            Structured,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot17"),
                sv_core::sym!("Row189ResourcesView10"),
                sv_core::sym!("Row189ResourcesRetirementAnchor61"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77CCE0"),
                sv_core::sym!("Row189ResourcesGlobal0E77CCE8"),
            ],
            [0x800, 0x30],
            0x88,
            [0x2d, 0],
            false,
            Structured,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot18"),
                sv_core::sym!("Row189ResourcesView11"),
                sv_core::sym!("Row189ResourcesRetirementAnchor62"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77CCF0"),
                sv_core::sym!("Row189ResourcesGlobal0E77CCF8"),
            ],
            [0x200, 8],
            0x88,
            [0x2d, 0],
            true,
            Structured,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot19"),
                sv_core::sym!("Row189ResourcesView12"),
                sv_core::sym!("Row189ResourcesRetirementAnchor63"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77CD10"),
                sv_core::sym!("Row189ResourcesGlobal0E77CD18"),
            ],
            [1, 4],
            0x88,
            [0xff, 0x2a],
            false,
            R32Uint,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot20"),
                sv_core::sym!("Row189ResourcesView13"),
                sv_core::sym!("Row189ResourcesRetirementAnchor64"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77CC30"),
                sv_core::sym!("Row189ResourcesGlobal0E77CC38"),
            ],
            [0x1000, 4],
            0x90,
            [0x27, 0],
            true,
            Raw,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot21"),
                sv_core::sym!("Row189ResourcesView14"),
                sv_core::sym!("Row189ResourcesRetirementAnchor65"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77CC40"),
                sv_core::sym!("Row189ResourcesGlobal0E77CC48"),
            ],
            [0x1000, 4],
            0x90,
            [0x27, 0],
            true,
            Raw,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot22"),
                sv_core::sym!("Row189ResourcesView15"),
                sv_core::sym!("Row189ResourcesRetirementAnchor66"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77CD00"),
                sv_core::sym!("Row189ResourcesGlobal0E77CD08"),
            ],
            [0x1000, 4],
            0x90,
            [0x27, 0],
            true,
            Raw,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot23"),
                sv_core::sym!("Row189ResourcesView16"),
                sv_core::sym!("Row189ResourcesRetirementAnchor67"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77BB70"),
                sv_core::sym!("Row189ResourcesGlobal0E77BB78"),
            ],
            [0xa00, 4],
            0x90,
            [0x27, 0],
            true,
            Raw,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot24"),
                sv_core::sym!("Row189ResourcesView17"),
                sv_core::sym!("Row189ResourcesRetirementAnchor68"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77BB80"),
                sv_core::sym!("Row189ResourcesGlobal0E77BB88"),
            ],
            [0x200, 8],
            0x88,
            [0x2d, 0],
            true,
            Structured,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot25"),
                sv_core::sym!("Row189ResourcesView18"),
                sv_core::sym!("Row189ResourcesRetirementAnchor69"),
            ],
            [
                sv_core::sym!("Row189ResourcesGlobal0E77CBA0"),
                sv_core::sym!("Row189ResourcesGlobal0E77CBA8"),
            ],
            [1, 4],
            0x88,
            [0x2d, 0],
            false,
            Structured,
        ),
    ]
});

const TAIL_COUNT: usize = 4;
static TAIL: std::sync::LazyLock<[Recipe; TAIL_COUNT]> = std::sync::LazyLock::new(|| {
    [
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot8"),
                0,
                sv_core::sym!("Row189ResourcesRetirementAnchor52"),
            ],
            [sv_core::sym!("Row189ResourcesGlobal0E77CDC0"), 0],
            [1, 4],
            8,
            [0x27, 0],
            true,
            Raw,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot9"),
                0,
                sv_core::sym!("Row189ResourcesRetirementAnchor53"),
            ],
            [sv_core::sym!("Row189ResourcesGlobal0E77CDC8"), 0],
            [1, 4],
            8,
            [0xff, 0x2a],
            true,
            R32Uint,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot10"),
                0,
                sv_core::sym!("Row189ResourcesRetirementAnchor54"),
            ],
            [sv_core::sym!("Row189ResourcesGlobal0E77CDD0"), 0],
            [1, 4],
            8,
            [0xff, 0x2b],
            true,
            R32Sint,
        ),
        recipe(
            [
                sv_core::sym!("Row189ResourcesRoot11"),
                0,
                sv_core::sym!("Row189ResourcesRetirementAnchor55"),
            ],
            [sv_core::sym!("Row189ResourcesGlobal0E77CDD8"), 0],
            [1, 4],
            8,
            [0xff, 0x29],
            true,
            R32Float,
        ),
    ]
});

struct TexelView {
    device: ash::Device,
    handle: vk::BufferView,
}

impl Drop for TexelView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.handle, None) };
    }
}
struct Root {
    buffer: OwnedBuffer,
    range: u64,
    storage_limit: u32,
    format: Option<(vk::Format, usize)>,
}

pub(crate) struct Row189View {
    texel: Option<TexelView>,
    root: Arc<Root>,
}

impl Row189View {
    pub(crate) fn texel(&self) -> Option<vk::BufferView> {
        self.texel.as_ref().map(|view| view.handle)
    }
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.buffer.handle())
            .range(self.root.range)
    }
}

#[derive(Default)]
struct Buffer {
    root: Option<Arc<Root>>,
    view: Option<Arc<Row189View>>,
    attempted: bool,
    viewed: bool,
}

impl Buffer {
    fn allocate(&mut self, count: usize, stride: usize, source: *const u8) -> Result<u32> {
        self.allocate_typed(count, stride, source, Structured, false)
    }

    fn allocate_typed(
        &mut self,
        count: usize,
        stride: usize,
        source: *const u8,
        binding: Binding,
        index: bool,
    ) -> Result<u32> {
        ensure!(!self.attempted, "duplicate row 189 root");
        let bytes = count.checked_mul(stride).context("row 189 size overflow")?;
        self.root = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            let flags = if source.is_null() {
                vk::MemoryPropertyFlags::DEVICE_LOCAL
            } else {
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
            };
            let size = bytes.next_multiple_of(0x80) as u64;
            let format = binding.format();
            let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
            if format.is_some() {
                usage |= vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                    | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;
            }
            if index {
                usage |= vk::BufferUsageFlags::INDEX_BUFFER;
            }
            let buffer = unsafe { OwnedBuffer::allocate(device, &memory, size, usage, flags) };
            let mut buffer = match buffer {
                Ok(buffer) => buffer,
                Err(error)
                    if matches!(
                        error.downcast_ref::<vk::Result>().copied(),
                        Some(
                            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                                | vk::Result::ERROR_TOO_MANY_OBJECTS
                        )
                    ) =>
                {
                    eprintln!("SkylineVice row 189 backing returned null: {error:#}");
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
            if !source.is_null() {
                // In the ordinal source only the high dword is explicitly initialized.
                // Transfer the original object representation without Rust byte reads.
                unsafe { std::ptr::copy_nonoverlapping(source, buffer.map_coherent()?, bytes) };
            }
            Ok(Some(Arc::new(Root {
                buffer,
                range: bytes as u64,
                storage_limit: limits.max_storage_buffer_range,
                format,
            })))
        })?;
        self.attempted = true;
        Ok(if self.root.is_some() { NATIVE } else { NULL })
    }

    fn view(&mut self, trap_null_root: bool) -> Result<u32> {
        ensure!(self.attempted && !self.viewed, "row 189 view out of order");
        self.viewed = true;
        let Some(root) = &self.root else {
            return Ok(if trap_null_root {
                STOCK_NULL_TRAP
            } else {
                NULL
            });
        };
        if root.range > u64::from(root.storage_limit) {
            eprintln!("SkylineVice row 189 full view exceeds the native storage range");
            return Ok(NULL);
        }
        let texel = if let Some((format, element_bytes)) = root.format {
            let allocation = with_startup_device(|instance, physical, device| {
                let properties =
                    unsafe { instance.get_physical_device_format_properties(physical, format) };
                let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
                let required = vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
                    | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER;
                ensure!(
                    properties.buffer_features.contains(required)
                        && root.range / element_bytes as u64
                            <= u64::from(limits.max_texel_buffer_elements),
                    "row 189 texel view exceeds native device capabilities"
                );
                let handle = unsafe {
                    device.create_buffer_view(
                        &vk::BufferViewCreateInfo::default()
                            .buffer(root.buffer.handle())
                            .format(format)
                            .range(root.range),
                        None,
                    )
                }?;
                Ok(TexelView {
                    device: device.clone(),
                    handle,
                })
            });
            match allocation {
                Ok(texel) => Some(texel),
                Err(error) => {
                    eprintln!("SkylineVice row 189 texel view returned null: {error:#}");
                    return Ok(NULL);
                }
            }
        } else {
            None
        };
        self.view = Some(Arc::new(Row189View {
            texel,
            root: root.clone(),
        }));
        Ok(NATIVE)
    }
}

#[derive(Default)]
struct Owner {
    image: usize,
    direct: [Buffer; 4],
    nested: [Buffer; NESTED_COUNT],
    tail: [Buffer; TAIL_COUNT],
    nested_template_shell: usize,
    nested_template: [Buffer; 3],
    tail_rotating_shell: usize,
    tail_rotating: [Buffer; 3],
    template_shell: usize,
    template: [Buffer; 3],
    rotating_shell: usize,
    rotating: [Buffer; 3],
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

fn at(image: usize, elf: usize) -> usize {
    image + SHIFT + elf
}

unsafe fn read<T: Copy>(pointer: usize, offset: usize) -> T {
    unsafe {
        (pointer as *const u8)
            .add(offset)
            .cast::<T>()
            .read_unaligned()
    }
}

unsafe fn null_cells(image: usize, cells: [usize; 2]) -> bool {
    cells
        .into_iter()
        .all(|cell| cell == 0 || unsafe { read::<usize>(at(image, cell), 0) } == 0)
}

unsafe fn source(descriptor: usize, expected: usize) -> Result<*const u8> {
    ensure!(descriptor != 0, "missing row 189 source descriptor");
    let (pointer, length): (usize, usize) = unsafe { (read(descriptor, 0), read(descriptor, 8)) };
    ensure!(
        pointer != 0 && length == expected && pointer.checked_add(length).is_some(),
        "unexpected row 189 source range"
    );
    Ok(pointer as *const u8)
}

fn verify_full_view(root: usize, descriptor: usize, prior: usize) -> Result<()> {
    ensure!(
        root == 0
            && prior == 0
            && descriptor != 0
            && unsafe {
                read::<u64>(descriptor, 0) == 0xffff_ffff_0000_0000
                    && read::<u32>(descriptor, 8) == 0
            },
        "row 189 full view inputs changed"
    );
    Ok(())
}
fn native_enabled() -> bool {
    skylinevice_startup_particle_effects_native.load(Ordering::Acquire) != 0
}

/// A consumer keeps the returned lease alive through the last GPU use.
pub(crate) fn row189_direct_view(image: usize, slot: usize) -> Result<Arc<Row189View>> {
    let index = PAIRS
        .iter()
        .position(|pair| pair.cells[1] == slot)
        .context("unknown row 189 slot")?;
    OWNER
        .lock()
        .ok()
        .context("row 189 owner poisoned")?
        .as_ref()
        .filter(|owner| owner.image == image)
        .and_then(|owner| owner.direct[index].view.clone())
        .context("missing row 189 view")
}

/// # Safety
/// Only the opcode-checked producer supplies the live original frame and spill.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_row189_resources(
    image: usize,
    caller: usize,
    site: usize,
    spill: usize,
    frame: usize,
    shell: usize,
) -> u32 {
    effect_bridge_result("row 189 resource producer", || {
        let template_index = TEMPLATE_ROOT.iter().position(|&root| root == site);
        let template = template_index.is_some() || site == *TEMPLATE_VIEWS;
        let nested_template = caller == at(image, *NESTED_TEMPLATE_CALLER);
        let nested = NESTED
            .iter()
            .position(|r| r.sites.root == site || r.sites.view == site);
        let tail = TAIL.iter().position(|r| r.sites.root == site);
        let parent = if template {
            if nested_template {
                *NESTED_TEMPLATE_CALLER
            } else {
                *TEMPLATE_CALLER
            }
        } else if site == *ROTATING_ROOTS {
            *SHELL_CALLER
        } else if nested.is_some() {
            *NESTED_CALLER
        } else {
            *CONSTRUCTOR_CALLER
        };
        if image == 0 || caller != at(image, parent) || !native_enabled() {
            return Ok(STOCK);
        }
        let mut tail_shell = false;
        if site == *ROTATING_ROOTS {
            let outer = unsafe { read::<usize>(frame, 0) };
            let outer_return = unsafe { read::<usize>(outer, 8) };
            if outer_return == at(image, *TAIL_SHELL_PARENT) {
                let parent = unsafe { read::<usize>(outer, 0) };
                if unsafe { read::<usize>(parent, 8) } != at(image, *TAIL_CONSTRUCTOR_PARENT) {
                    return Ok(STOCK);
                }
                tail_shell = true;
            } else if outer_return != at(image, *SHELL_PARENT) {
                return Ok(STOCK);
            }
        }
        let mut active = OWNER.lock().ok().context("row 189 owner poisoned")?;
        if active.is_none() {
            ensure!(
                site == PAIRS[0].root,
                "row 189 resource sequence did not start at its first root"
            );
            *active = Some(Owner {
                image,
                ..Owner::default()
            });
        }
        let owner = active.as_mut().unwrap();
        ensure!(owner.image == image, "row 189 startup generation changed");
        let arg = |offset| unsafe { read::<usize>(spill, offset) };

        if template {
            let (cell, owner_shell, buffers, stride, flags, format, binding) = if nested_template {
                (
                    *NESTED_TEMPLATE_OWNER,
                    &mut owner.nested_template_shell,
                    &mut owner.nested_template,
                    4,
                    0x188,
                    [0xff, 0x2a],
                    R32Uint,
                )
            } else {
                (
                    *TEMPLATE_OWNER,
                    &mut owner.template_shell,
                    &mut owner.template,
                    0x1c,
                    0x88,
                    [0x2d, 0],
                    Structured,
                )
            };
            ensure!(
                shell != 0
                    && shell == unsafe { read(at(image, cell), 0) }
                    && unsafe { read::<u32>(shell, 0x54) } == 2,
                "wrong row 189 initialized shell"
            );
            if template_index == Some(0) {
                ensure!(*owner_shell == 0, "row 189 initialized shell already owned");
                *owner_shell = shell;
            }
            ensure!(*owner_shell == shell, "row 189 initialized shell changed");
            if let Some(index) = template_index {
                ensure!(
                    arg(0x20) as u32 == 0x200
                        && arg(0x28) as u32 == stride as u32
                        && arg(0x30) as u32 == 2
                        && arg(0x18) as u32 == flags
                        && arg(0x10) as u32 == 2
                        && arg(0xd0) == format[0]
                        && arg(0xd8) == format[1]
                        && arg(0xe0) == 0,
                    "row 189 initialized root inputs changed"
                );
                return buffers[index].allocate_typed(
                    0x200,
                    stride,
                    unsafe { source(arg(0x38), 0x200 * stride) }?,
                    binding,
                    false,
                );
            }
            for buffer in buffers {
                buffer.view(false)?;
            }
            return Ok(STOCK); // Keep the stock CPU null-slot stores.
        }
        if site == *ROTATING_ROOTS {
            let (cell, owner_shell, buffers, count, stride, mode) = if tail_shell {
                (
                    *TAIL_SHELL_OWNER,
                    &mut owner.tail_rotating_shell,
                    &mut owner.tail_rotating,
                    0x2000,
                    0x28,
                    0,
                )
            } else {
                (
                    *ROTATING_OWNER,
                    &mut owner.rotating_shell,
                    &mut owner.rotating,
                    0x200,
                    0x58c,
                    2,
                )
            };
            let shell = arg(0x20);
            ensure!(
                shell != 0
                    && shell == unsafe { read(at(image, cell), 0) }
                    && *owner_shell == 0
                    && arg(0x28) as u32 == mode
                    && arg(0x38) == at(image, (*crate::startup_bank_ring::CHILD_THUNK_ELF))
                    && [0, 8, 0x10, 0x18]
                        .into_iter()
                        .all(|off| unsafe { read::<usize>(shell, off) } == 0),
                "row 189 rotating shell identity changed"
            );
            // r54-q1: the closure record is {&count, &stride, &kind, &source, &flags,
            // &lane mode (1), &tag, &alt} (02F3FBF2..02F3FC69). The r53 check read it one
            // slot early (source as flags), so every row-189 shell was refused at 02F3FC79.
            let request = unsafe {
                crate::startup_bank_ring::decode(image, frame, shell, mode, arg(0x30), arg(0x38))
            }?;
            ensure!(
                request.count == count as u32
                    && request.stride == stride as u32
                    && request.source == 0
                    && request.flags == 8
                    && request.is_wrapper_shape()
                    && request.lanes() == if mode == 2 { 3 } else { 2 },
                "row 189 rotating shell shape changed: {request:?}"
            );
            unsafe {
                (shell as *mut u8)
                    .add(0x18)
                    .cast::<u32>()
                    .write_unaligned(mode)
            };
            let mut children: [Buffer; 3] = Default::default();
            let count_slots = if mode == 2 { 3 } else { 2 };
            for buffer in &mut children[..count_slots] {
                if buffer.allocate(count, stride, std::ptr::null())? == NULL {
                    return Ok(NULL); // Stock wrapper diagnostics and unwind.
                }
            }
            *buffers = children;
            *owner_shell = shell;
            return Ok(NATIVE);
        }
        if let Some((recipe, buffer)) = nested
            .map(|idx| (&NESTED[idx], &mut owner.nested[idx]))
            .or_else(|| tail.map(|idx| (&TAIL[idx], &mut owner.tail[idx])))
        {
            ensure!(
                unsafe { null_cells(image, recipe.sites.cells) },
                "row 189 recipe slots occupied"
            );
            if site == recipe.sites.view {
                return verify_full_view(arg(0x20), arg(0x28), arg(0x30))
                    .and_then(|()| buffer.view(true));
            }
            let descriptor = arg(0x38);
            ensure!(
                arg(0x20) as u32 == recipe.count as u32
                    && arg(0x28) as u32 == recipe.sites.stride as u32
                    && arg(0x30) as u32 == 1
                    && arg(0x18) as u32 == recipe.flags
                    && arg(0x10) as u32 == 0
                    && arg(0xd0) == recipe.format[0]
                    && arg(0xd8) == recipe.format[1]
                    && arg(0xe0) == 0,
                "row 189 recipe root inputs changed at ELF {site:#x}"
            );
            let source = if recipe.initialized {
                unsafe { source(descriptor, recipe.count * recipe.sites.stride) }?
            } else {
                ensure!(descriptor == 0, "unexpected initialized row 189 recipe");
                std::ptr::null()
            };
            let status = buffer.allocate_typed(
                recipe.count,
                recipe.sites.stride,
                source,
                recipe.binding,
                recipe.flags & 0x10 != 0,
            )?;
            if recipe.sites.view == 0 && status == NATIVE {
                let status = buffer.view(false)?;
                if status == NULL {
                    drop(buffer.root.take()); // Combined factory frees on descriptor failure.
                }
                return Ok(status);
            }
            return Ok(status);
        }
        let index = PAIRS
            .iter()
            .position(|pair| pair.root == site || pair.view == site)
            .context("unknown row 189 producer")?;
        let pair = PAIRS[index];
        ensure!(
            unsafe { null_cells(image, pair.cells) },
            "row 189 legacy slots occupied"
        );
        let buffer = &mut owner.direct[index];
        if site == pair.root {
            let descriptor = arg(0x38);
            ensure!(
                arg(0x20) as u32 == 0xc800
                    && arg(0x28) as u32 == pair.stride as u32
                    && arg(0x30) as u32 == 1
                    && arg(0x18) as u32 == 0x88
                    && arg(0x10) as u32 == 0
                    && arg(0xd0) == 0x2d
                    && arg(0xd8) == 0
                    && arg(0xe0) == 0,
                "row 189 direct root inputs changed"
            );
            let data = if pair.stride == 8 {
                unsafe { source(descriptor, 0x64000) }?
            } else {
                ensure!(descriptor == 0, "unexpected row 189 root source");
                std::ptr::null()
            };
            buffer.allocate(0xc800, pair.stride, data)
        } else {
            verify_full_view(arg(0x20), arg(0x28), arg(0x30))?;
            buffer.view(true)
        }
    })
    .unwrap_or(REJECT)
}

/// # Safety
/// Only the opcode-checked original cleanup sites supply the live title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_row189_resources(
    image: usize,
    site: usize,
) -> u32 {
    effect_bridge_result("row 189 resource retirement", || {
        let mut active = OWNER.lock().ok().context("row 189 owner poisoned")?;
        let Some(owner) = active.as_mut() else {
            return Ok(STOCK);
        };
        ensure!(owner.image == image, "row 189 release image changed");

        let recipe = NESTED
            .iter()
            .position(|r| r.sites.retire == site)
            .map(|index| (NESTED[index].sites.cells, &mut owner.nested[index]))
            .or_else(|| {
                TAIL.iter()
                    .position(|r| r.sites.retire == site)
                    .map(|index| (TAIL[index].sites.cells, &mut owner.tail[index]))
            });
        if let Some((cells, buffer)) = recipe {
            if buffer.attempted {
                ensure!(
                    unsafe { null_cells(image, cells) },
                    "row 189 recipe teardown changed"
                );
                drop(buffer.view.take());
                *buffer = Buffer::default();
            }
        } else if let Some(index) = PAIRS.iter().position(|pair| pair.retire == site) {
            let buffer = &mut owner.direct[index];
            if buffer.attempted {
                ensure!(
                    unsafe { null_cells(image, PAIRS[index].cells) },
                    "row 189 legacy identity changed"
                );
                drop(buffer.view.take());
                *buffer = Buffer::default();
            }
        } else {
            let (shell, cell, buffers) = match site {
                candidate if candidate == sv_core::sym!("Row189ResourcesRetirementAnchor50") => (
                    &mut owner.template_shell,
                    *TEMPLATE_OWNER,
                    &mut owner.template,
                ),
                candidate if candidate == sv_core::sym!("Row189ResourcesRetirementAnchor49") => (
                    &mut owner.rotating_shell,
                    *ROTATING_OWNER,
                    &mut owner.rotating,
                ),
                candidate if candidate == sv_core::sym!("Row189ResourcesRetirementAnchor51") => (
                    &mut owner.nested_template_shell,
                    *NESTED_TEMPLATE_OWNER,
                    &mut owner.nested_template,
                ),
                candidate if candidate == sv_core::sym!("Row189ResourcesRetirementAnchor70") => (
                    &mut owner.tail_rotating_shell,
                    *TAIL_SHELL_OWNER,
                    &mut owner.tail_rotating,
                ),
                _ => anyhow::bail!("unknown row 189 cleanup cut"),
            };
            if *shell != 0 {
                ensure!(
                    *shell == unsafe { read(at(image, cell), 0) },
                    "row 189 shell generation changed"
                );
                ensure!(
                    [0, 8, 0x10]
                        .into_iter()
                        .all(|offset| unsafe { read::<usize>(*shell, offset) } == 0),
                    "row 189 legacy shell roots changed"
                );
                if cell == *TEMPLATE_OWNER || cell == *NESTED_TEMPLATE_OWNER {
                    ensure!(
                        [0x58, 0x60, 0x68, 0x70]
                            .into_iter()
                            .all(|offset| unsafe { read::<usize>(*shell, offset) } == 0),
                        "row 189 legacy shell views changed"
                    );
                }
                for buffer in buffers.iter_mut() {
                    drop(buffer.view.take());
                }
                *buffers = Default::default();
                *shell = 0;
            }
        }
        if owner.direct.iter().all(|buffer| !buffer.attempted)
            && owner.template_shell == 0
            && owner.rotating_shell == 0
            && owner.nested_template_shell == 0
            && owner.tail_rotating_shell == 0
            && owner
                .nested
                .iter()
                .chain(&owner.tail)
                .all(|buffer| !buffer.attempted)
        {
            *active = None;
        }
        Ok(STOCK)
    })
    .unwrap_or(REJECT)
}
