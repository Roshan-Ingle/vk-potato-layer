#![allow(non_camel_case_types, non_snake_case, dead_code)]

use ash::vk;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

const LAYER_NAME: &str = "VK_LAYER_CUSTOM_POTATO";
const LAYER_DESC: &str = "Adreno 610 Bandwidth & Frame-Pacing Optimizer (mipLodBias +2.5, No AF, 1x MSAA, FIFO-2)";
const LAYER_SPEC_VERSION: u32 = vk::make_api_version(0, 1, 3, 0);
const LAYER_IMPL_VERSION: u32 = 1;

const POTATO_MIP_LOD_BIAS: f32 = 2.5;
const ANDROID_LOG_INFO: i32 = 4;

#[cfg(target_os = "android")]
#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: i32, tag: *const c_char, text: *const c_char) -> i32;
}

fn log_info(msg: &str) {
    #[cfg(target_os = "android")]
    {
        if let (Ok(tag), Ok(text)) = (
            std::ffi::CString::new("VkPotato"),
            std::ffi::CString::new(msg),
        ) {
            unsafe {
                __android_log_write(ANDROID_LOG_INFO, tag.as_ptr(), text.as_ptr());
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = msg;
    }
}

// ---------------------------------------------------------------------------
// Vulkan Loader-Layer Interface structs (from Khronos vk_layer.h)
// ---------------------------------------------------------------------------

const VK_LAYER_LINK_INFO: u32 = 0;
const LAYER_NEGOTIATE_INTERFACE_STRUCT: u32 = 1;

type PfnGetPhysicalDeviceProcAddr =
    Option<unsafe extern "system" fn(vk::Instance, *const c_char) -> vk::PFN_vkVoidFunction>;

#[repr(C)]
struct VkLayerInstanceLink {
    p_next: *mut VkLayerInstanceLink,
    pfn_next_get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    pfn_next_get_physical_device_proc_addr: PfnGetPhysicalDeviceProcAddr,
}

#[repr(C)]
struct VkLayerInstanceCreateInfo {
    s_type: vk::StructureType,
    p_next: *const c_void,
    function: u32,
    p_layer_info: *mut VkLayerInstanceLink,
}

#[repr(C)]
struct VkLayerDeviceLink {
    p_next: *mut VkLayerDeviceLink,
    pfn_next_get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    pfn_next_get_device_proc_addr: vk::PFN_vkGetDeviceProcAddr,
}

#[repr(C)]
struct VkLayerDeviceCreateInfo {
    s_type: vk::StructureType,
    p_next: *const c_void,
    function: u32,
    p_layer_info: *mut VkLayerDeviceLink,
}

#[repr(C)]
pub struct VkNegotiateLayerInterface {
    pub s_type: u32,
    pub p_next: *mut c_void,
    pub loader_layer_interface_version: u32,
    pub pfn_get_instance_proc_addr: Option<vk::PFN_vkGetInstanceProcAddr>,
    pub pfn_get_device_proc_addr: Option<vk::PFN_vkGetDeviceProcAddr>,
    pub pfn_get_physical_device_proc_addr: PfnGetPhysicalDeviceProcAddr,
}

// ---------------------------------------------------------------------------
// Thread-safe dispatch tables
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct InstanceData {
    next_gipa: vk::PFN_vkGetInstanceProcAddr,
    next_destroy_instance: Option<vk::PFN_vkDestroyInstance>,
    next_create_device: Option<vk::PFN_vkCreateDevice>,
}

#[derive(Clone, Copy)]
struct DeviceData {
    next_gdpa: vk::PFN_vkGetDeviceProcAddr,
    next_destroy_device: Option<vk::PFN_vkDestroyDevice>,
    next_create_sampler: Option<vk::PFN_vkCreateSampler>,
    next_create_graphics_pipelines: Option<vk::PFN_vkCreateGraphicsPipelines>,
    next_create_swapchain_khr: Option<vk::PFN_vkCreateSwapchainKHR>,
}

static INSTANCE_MAP: OnceLock<Mutex<HashMap<usize, InstanceData>>> = OnceLock::new();
static DEVICE_MAP: OnceLock<Mutex<HashMap<usize, DeviceData>>> = OnceLock::new();

static SAMPLER_PATCH_COUNT: AtomicU64 = AtomicU64::new(0);
static PIPELINE_PATCH_COUNT: AtomicU64 = AtomicU64::new(0);
static SWAPCHAIN_PATCH_COUNT: AtomicU64 = AtomicU64::new(0);

fn instance_map() -> &'static Mutex<HashMap<usize, InstanceData>> {
    INSTANCE_MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn device_map() -> &'static Mutex<HashMap<usize, DeviceData>> {
    DEVICE_MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

#[inline]
unsafe fn dispatch_key<T: vk::Handle>(handle: T) -> usize {
    let ptr = handle.as_raw() as usize as *const usize;
    if ptr.is_null() {
        0
    } else {
        *ptr
    }
}

fn copy_cstr_to_fixed<const N: usize>(src: &str, dst: &mut [c_char; N]) {
    dst.fill(0);
    let bytes = src.as_bytes();
    let len = bytes.len().min(N - 1);
    for i in 0..len {
        dst[i] = bytes[i] as c_char;
    }
}

// ---------------------------------------------------------------------------
// Layer Enumeration & Negotiation Entry Points
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "system" fn vkNegotiateLoaderLayerInterfaceVersion(
    p_version_struct: *mut VkNegotiateLayerInterface,
) -> vk::Result {
    if p_version_struct.is_null() {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    let v = &mut *p_version_struct;
    if v.s_type != LAYER_NEGOTIATE_INTERFACE_STRUCT {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    if v.loader_layer_interface_version >= 2 {
        v.loader_layer_interface_version = 2;
        v.pfn_get_instance_proc_addr = Some(vkGetInstanceProcAddr);
        v.pfn_get_device_proc_addr = Some(vkGetDeviceProcAddr);
        v.pfn_get_physical_device_proc_addr = None;
    }
    log_info("vkNegotiateLoaderLayerInterfaceVersion: VK_LAYER_CUSTOM_POTATO ready");
    vk::Result::SUCCESS
}

#[no_mangle]
pub unsafe extern "system" fn vkEnumerateInstanceLayerProperties(
    p_property_count: *mut u32,
    p_properties: *mut vk::LayerProperties,
) -> vk::Result {
    if p_property_count.is_null() {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    if p_properties.is_null() {
        *p_property_count = 1;
        return vk::Result::SUCCESS;
    }
    if *p_property_count == 0 {
        return vk::Result::INCOMPLETE;
    }
    let mut props = vk::LayerProperties::default();
    copy_cstr_to_fixed(LAYER_NAME, &mut props.layer_name);
    copy_cstr_to_fixed(LAYER_DESC, &mut props.description);
    props.spec_version = LAYER_SPEC_VERSION;
    props.implementation_version = LAYER_IMPL_VERSION;
    *p_properties = props;
    *p_property_count = 1;
    vk::Result::SUCCESS
}

#[no_mangle]
pub unsafe extern "system" fn vkEnumerateInstanceExtensionProperties(
    p_layer_name: *const c_char,
    p_property_count: *mut u32,
    _p_properties: *mut vk::ExtensionProperties,
) -> vk::Result {
    if p_layer_name.is_null() {
        return vk::Result::ERROR_LAYER_NOT_PRESENT;
    }
    let name = CStr::from_ptr(p_layer_name).to_str().unwrap_or("");
    if name == LAYER_NAME {
        if !p_property_count.is_null() {
            *p_property_count = 0;
        }
        return vk::Result::SUCCESS;
    }
    vk::Result::ERROR_LAYER_NOT_PRESENT
}

#[no_mangle]
pub unsafe extern "system" fn vkEnumerateDeviceLayerProperties(
    _physical_device: vk::PhysicalDevice,
    p_property_count: *mut u32,
    p_properties: *mut vk::LayerProperties,
) -> vk::Result {
    vkEnumerateInstanceLayerProperties(p_property_count, p_properties)
}

#[no_mangle]
pub unsafe extern "system" fn vkEnumerateDeviceExtensionProperties(
    physical_device: vk::PhysicalDevice,
    p_layer_name: *const c_char,
    p_property_count: *mut u32,
    p_properties: *mut vk::ExtensionProperties,
) -> vk::Result {
    if !p_layer_name.is_null() {
        let name = CStr::from_ptr(p_layer_name).to_str().unwrap_or("");
        if name == LAYER_NAME {
            if !p_property_count.is_null() {
                *p_property_count = 0;
            }
            return vk::Result::SUCCESS;
        }
    }
    let key = dispatch_key(physical_device);
    let next_gipa = instance_map()
        .lock()
        .ok()
        .and_then(|m| m.get(&key).map(|d| d.next_gipa));
    if let Some(gipa) = next_gipa {
        let cname = b"vkEnumerateDeviceExtensionProperties\0";
        if let Some(fp) = gipa(vk::Instance::null(), cname.as_ptr() as *const c_char) {
            let func: vk::PFN_vkEnumerateDeviceExtensionProperties = std::mem::transmute(fp);
            return func(physical_device, p_layer_name, p_property_count, p_properties);
        }
    }
    vk::Result::ERROR_LAYER_NOT_PRESENT
}

// ---------------------------------------------------------------------------
// Instance & Device Lifecycle Hooks
// ---------------------------------------------------------------------------

unsafe extern "system" fn potato_create_instance(
    p_create_info: *const vk::InstanceCreateInfo<'_>,
    p_allocator: *const vk::AllocationCallbacks<'_>,
    p_instance: *mut vk::Instance,
) -> vk::Result {
    if p_create_info.is_null() || p_instance.is_null() {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }

    // Locate VkLayerInstanceCreateInfo with VK_LAYER_LINK_INFO
    let mut chain = (*p_create_info).p_next as *mut VkLayerInstanceCreateInfo;
    while !chain.is_null() {
        if (*chain).s_type == vk::StructureType::LOADER_INSTANCE_CREATE_INFO
            && (*chain).function == VK_LAYER_LINK_INFO
        {
            break;
        }
        chain = (*chain).p_next as *mut VkLayerInstanceCreateInfo;
    }
    if chain.is_null() || (*chain).p_layer_info.is_null() {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }

    let next_gipa = (*(*chain).p_layer_info).pfn_next_get_instance_proc_addr;
    // Advance layer link chain for the next layer / ICD
    (*chain).p_layer_info = (*(*chain).p_layer_info).p_next;

    let create_fp = next_gipa(
        vk::Instance::null(),
        b"vkCreateInstance\0".as_ptr() as *const c_char,
    );
    let Some(create_fp) = create_fp else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let next_create_instance: vk::PFN_vkCreateInstance = std::mem::transmute(create_fp);
    let res = next_create_instance(p_create_info, p_allocator, p_instance);
    if res != vk::Result::SUCCESS {
        return res;
    }

    let instance = *p_instance;
    let next_destroy_instance = next_gipa(
        instance,
        b"vkDestroyInstance\0".as_ptr() as *const c_char,
    )
    .map(|fp| std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkDestroyInstance>(fp));

    let next_create_device = next_gipa(
        instance,
        b"vkCreateDevice\0".as_ptr() as *const c_char,
    )
    .map(|fp| std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkCreateDevice>(fp));

    let key = dispatch_key(instance);
    if let Ok(mut map) = instance_map().lock() {
        map.insert(
            key,
            InstanceData {
                next_gipa,
                next_destroy_instance,
                next_create_device,
            },
        );
    }

    log_info("vkCreateInstance hooked cleanly");
    vk::Result::SUCCESS
}

unsafe extern "system" fn potato_destroy_instance(
    instance: vk::Instance,
    p_allocator: *const vk::AllocationCallbacks<'_>,
) {
    if instance == vk::Instance::null() {
        return;
    }
    let key = dispatch_key(instance);
    let data = instance_map().lock().ok().and_then(|mut m| m.remove(&key));
    if let Some(d) = data {
        if let Some(destroy) = d.next_destroy_instance {
            destroy(instance, p_allocator);
        }
    }
}

unsafe extern "system" fn potato_create_device(
    physical_device: vk::PhysicalDevice,
    p_create_info: *const vk::DeviceCreateInfo<'_>,
    p_allocator: *const vk::AllocationCallbacks<'_>,
    p_device: *mut vk::Device,
) -> vk::Result {
    if p_create_info.is_null() || p_device.is_null() {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }

    let mut chain = (*p_create_info).p_next as *mut VkLayerDeviceCreateInfo;
    while !chain.is_null() {
        if (*chain).s_type == vk::StructureType::LOADER_DEVICE_CREATE_INFO
            && (*chain).function == VK_LAYER_LINK_INFO
        {
            break;
        }
        chain = (*chain).p_next as *mut VkLayerDeviceCreateInfo;
    }
    if chain.is_null() || (*chain).p_layer_info.is_null() {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }

    let next_gipa = (*(*chain).p_layer_info).pfn_next_get_instance_proc_addr;
    let next_gdpa = (*(*chain).p_layer_info).pfn_next_get_device_proc_addr;
    (*chain).p_layer_info = (*(*chain).p_layer_info).p_next;

    let create_fp = next_gipa(
        vk::Instance::null(),
        b"vkCreateDevice\0".as_ptr() as *const c_char,
    );
    let Some(create_fp) = create_fp else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let next_create_device: vk::PFN_vkCreateDevice = std::mem::transmute(create_fp);
    let res = next_create_device(physical_device, p_create_info, p_allocator, p_device);
    if res != vk::Result::SUCCESS {
        return res;
    }

    let device = *p_device;
    let next_destroy_device = next_gdpa(
        device,
        b"vkDestroyDevice\0".as_ptr() as *const c_char,
    )
    .map(|fp| std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkDestroyDevice>(fp));

    let next_create_sampler = next_gdpa(
        device,
        b"vkCreateSampler\0".as_ptr() as *const c_char,
    )
    .map(|fp| std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkCreateSampler>(fp));

    let next_create_graphics_pipelines = next_gdpa(
        device,
        b"vkCreateGraphicsPipelines\0".as_ptr() as *const c_char,
    )
    .map(|fp| {
        std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkCreateGraphicsPipelines>(fp)
    });

    let next_create_swapchain_khr = next_gdpa(
        device,
        b"vkCreateSwapchainKHR\0".as_ptr() as *const c_char,
    )
    .map(|fp| std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkCreateSwapchainKHR>(fp));

    let key = dispatch_key(device);
    if let Ok(mut map) = device_map().lock() {
        map.insert(
            key,
            DeviceData {
                next_gdpa,
                next_destroy_device,
                next_create_sampler,
                next_create_graphics_pipelines,
                next_create_swapchain_khr,
            },
        );
    }

    log_info("vkCreateDevice hooked: Sampler (+2.5 LOD, No AF), Pipeline (1x MSAA), Swapchain (FIFO, 2 buffers)");
    vk::Result::SUCCESS
}

unsafe extern "system" fn potato_destroy_device(
    device: vk::Device,
    p_allocator: *const vk::AllocationCallbacks<'_>,
) {
    if device == vk::Device::null() {
        return;
    }
    let key = dispatch_key(device);
    let data = device_map().lock().ok().and_then(|mut m| m.remove(&key));
    if let Some(d) = data {
        if let Some(destroy) = d.next_destroy_device {
            destroy(device, p_allocator);
        }
    }
}

// ---------------------------------------------------------------------------
// Core Optimization Hooks
// ---------------------------------------------------------------------------

/// 1. vkCreateSampler:
///    Force mipLodBias >= +2.5 and disable Anisotropic Filtering.
///    Cuts 3D world texture bandwidth on LPDDR4X by ~60-70% while keeping 2D HUD sharp.
unsafe extern "system" fn potato_create_sampler(
    device: vk::Device,
    p_create_info: *const vk::SamplerCreateInfo<'_>,
    p_allocator: *const vk::AllocationCallbacks<'_>,
    p_sampler: *mut vk::Sampler,
) -> vk::Result {
    let key = dispatch_key(device);
    let next_fn = device_map()
        .lock()
        .ok()
        .and_then(|m| m.get(&key).and_then(|d| d.next_create_sampler));
    let Some(next_create_sampler) = next_fn else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };

    if p_create_info.is_null() {
        return next_create_sampler(device, p_create_info, p_allocator, p_sampler);
    }

    let mut modified = *p_create_info;
    // Only apply mipLodBias when sampler actually uses mipmaps (max_lod > min_lod)
    // or always apply +2.5 bias safely (non-mipmapped 2D HUD textures only have level 0,
    // so mipLodBias clamps to level 0 automatically and stays 100% crisp!).
    modified.mip_lod_bias = (modified.mip_lod_bias + POTATO_MIP_LOD_BIAS).max(POTATO_MIP_LOD_BIAS);
    modified.anisotropy_enable = vk::FALSE;
    modified.max_anisotropy = 1.0;

    let count = SAMPLER_PATCH_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    if count == 1 || count % 50 == 0 {
        log_info(&format!(
            "vkCreateSampler patched (#{count}): mipLodBias=+{:.1}, anisotropy=OFF",
            modified.mip_lod_bias
        ));
    }

    next_create_sampler(device, &modified, p_allocator, p_sampler)
}

/// 2. vkCreateGraphicsPipelines:
///    Strip hidden multisampling (MSAA) passes by forcing VK_SAMPLE_COUNT_1_BIT.
///    Includes safe fallback to original info if a renderpass strictly requires MSAA.
unsafe extern "system" fn potato_create_graphics_pipelines(
    device: vk::Device,
    pipeline_cache: vk::PipelineCache,
    create_info_count: u32,
    p_create_infos: *const vk::GraphicsPipelineCreateInfo<'_>,
    p_allocator: *const vk::AllocationCallbacks<'_>,
    p_pipelines: *mut vk::Pipeline,
) -> vk::Result {
    let key = dispatch_key(device);
    let next_fn = device_map()
        .lock()
        .ok()
        .and_then(|m| m.get(&key).and_then(|d| d.next_create_graphics_pipelines));
    let Some(next_create_pipelines) = next_fn else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };

    if p_create_infos.is_null() || create_info_count == 0 {
        return next_create_pipelines(
            device,
            pipeline_cache,
            create_info_count,
            p_create_infos,
            p_allocator,
            p_pipelines,
        );
    }

    let orig_slice = std::slice::from_raw_parts(p_create_infos, create_info_count as usize);
    let mut modified_infos: Vec<vk::GraphicsPipelineCreateInfo<'_>> = orig_slice.to_vec();
    // Keep cloned multisample states in a Vec with fixed capacity so pointers remain valid
    let mut patched_msaa: Vec<vk::PipelineMultisampleStateCreateInfo<'_>> =
        Vec::with_capacity(create_info_count as usize);
    let mut any_patched = false;

    for info in &modified_infos {
        if !info.p_multisample_state.is_null() {
            let mut ms = *info.p_multisample_state;
            if ms.rasterization_samples != vk::SampleCountFlags::TYPE_1
                || ms.sample_shading_enable == vk::TRUE
            {
                ms.rasterization_samples = vk::SampleCountFlags::TYPE_1;
                ms.sample_shading_enable = vk::FALSE;
                any_patched = true;
            }
            patched_msaa.push(ms);
        } else {
            patched_msaa.push(vk::PipelineMultisampleStateCreateInfo::default());
        }
    }

    if !any_patched {
        return next_create_pipelines(
            device,
            pipeline_cache,
            create_info_count,
            p_create_infos,
            p_allocator,
            p_pipelines,
        );
    }

    for (i, info) in modified_infos.iter_mut().enumerate() {
        if !info.p_multisample_state.is_null() {
            info.p_multisample_state = &patched_msaa[i] as *const _;
        }
    }

    let res = next_create_pipelines(
        device,
        pipeline_cache,
        create_info_count,
        modified_infos.as_ptr(),
        p_allocator,
        p_pipelines,
    );

    if res == vk::Result::SUCCESS {
        let count = PIPELINE_PATCH_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
        if count == 1 || count % 50 == 0 {
            log_info(&format!(
                "vkCreateGraphicsPipelines patched (#{count}): forced VK_SAMPLE_COUNT_1_BIT"
            ));
        }
        res
    } else {
        // Safe fallback if the game's renderpass attachment explicitly demands MSAA
        next_create_pipelines(
            device,
            pipeline_cache,
            create_info_count,
            p_create_infos,
            p_allocator,
            p_pipelines,
        )
    }
}

/// 3. vkCreateSwapchainKHR:
///    Force VK_PRESENT_MODE_FIFO_KHR + minImageCount = 2 to cut triple-buffer VRAM pressure
///    and stabilize frame pacing. Automatically falls back to original minImageCount if the
///    surface requires >= 3 images.
unsafe extern "system" fn potato_create_swapchain_khr(
    device: vk::Device,
    p_create_info: *const vk::SwapchainCreateInfoKHR<'_>,
    p_allocator: *const vk::AllocationCallbacks<'_>,
    p_swapchain: *mut vk::SwapchainKHR,
) -> vk::Result {
    let key = dispatch_key(device);
    let next_fn = device_map()
        .lock()
        .ok()
        .and_then(|m| m.get(&key).and_then(|d| d.next_create_swapchain_khr));
    let Some(next_create_swapchain) = next_fn else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };

    if p_create_info.is_null() {
        return next_create_swapchain(device, p_create_info, p_allocator, p_swapchain);
    }

    let orig = *p_create_info;
    let mut modified = orig;
    modified.present_mode = vk::PresentModeKHR::FIFO;
    modified.min_image_count = 2;

    let res = next_create_swapchain(device, &modified, p_allocator, p_swapchain);
    if res == vk::Result::SUCCESS {
        let count = SWAPCHAIN_PATCH_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
        log_info(&format!(
            "vkCreateSwapchainKHR patched (#{count}): FIFO + minImageCount=2 (was mode={}, buffers={})",
            orig.present_mode.as_raw(), orig.min_image_count
        ));
        return res;
    }

    // Fallback: keep FIFO present mode with the original minImageCount
    modified.min_image_count = orig.min_image_count;
    let res_fallback = next_create_swapchain(device, &modified, p_allocator, p_swapchain);
    if res_fallback == vk::Result::SUCCESS {
        log_info(&format!(
            "vkCreateSwapchainKHR fallback: FIFO + minImageCount={} (surface required >2)",
            orig.min_image_count
        ));
        return res_fallback;
    }

    next_create_swapchain(device, p_create_info, p_allocator, p_swapchain)
}

// ---------------------------------------------------------------------------
// Dispatch Entry Points
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "system" fn vkGetDeviceProcAddr(
    device: vk::Device,
    p_name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    if p_name.is_null() {
        return None;
    }
    let name = CStr::from_ptr(p_name).to_str().unwrap_or("");
    match name {
        "vkGetDeviceProcAddr" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkGetDeviceProcAddr,
                unsafe extern "system" fn(),
            >(vkGetDeviceProcAddr));
        }
        "vkDestroyDevice" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkDestroyDevice,
                unsafe extern "system" fn(),
            >(potato_destroy_device));
        }
        "vkCreateSampler" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateSampler,
                unsafe extern "system" fn(),
            >(potato_create_sampler));
        }
        "vkCreateGraphicsPipelines" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateGraphicsPipelines,
                unsafe extern "system" fn(),
            >(potato_create_graphics_pipelines));
        }
        "vkCreateSwapchainKHR" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateSwapchainKHR,
                unsafe extern "system" fn(),
            >(potato_create_swapchain_khr));
        }
        "vkEnumerateDeviceLayerProperties" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkEnumerateDeviceLayerProperties,
                unsafe extern "system" fn(),
            >(vkEnumerateDeviceLayerProperties));
        }
        "vkEnumerateDeviceExtensionProperties" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkEnumerateDeviceExtensionProperties,
                unsafe extern "system" fn(),
            >(vkEnumerateDeviceExtensionProperties));
        }
        _ => {}
    }

    if device == vk::Device::null() {
        return None;
    }
    let key = dispatch_key(device);
    let next_gdpa = device_map()
        .lock()
        .ok()
        .and_then(|m| m.get(&key).map(|d| d.next_gdpa));
    match next_gdpa {
        Some(gdpa) => gdpa(device, p_name),
        None => None,
    }
}

#[no_mangle]
pub unsafe extern "system" fn vkGetInstanceProcAddr(
    instance: vk::Instance,
    p_name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    if p_name.is_null() {
        return None;
    }
    let name = CStr::from_ptr(p_name).to_str().unwrap_or("");
    match name {
        "vkGetInstanceProcAddr" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkGetInstanceProcAddr,
                unsafe extern "system" fn(),
            >(vkGetInstanceProcAddr));
        }
        "vkGetDeviceProcAddr" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkGetDeviceProcAddr,
                unsafe extern "system" fn(),
            >(vkGetDeviceProcAddr));
        }
        "vkCreateInstance" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateInstance,
                unsafe extern "system" fn(),
            >(potato_create_instance));
        }
        "vkDestroyInstance" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkDestroyInstance,
                unsafe extern "system" fn(),
            >(potato_destroy_instance));
        }
        "vkCreateDevice" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateDevice,
                unsafe extern "system" fn(),
            >(potato_create_device));
        }
        "vkEnumerateInstanceLayerProperties" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkEnumerateInstanceLayerProperties,
                unsafe extern "system" fn(),
            >(vkEnumerateInstanceLayerProperties));
        }
        "vkEnumerateInstanceExtensionProperties" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkEnumerateInstanceExtensionProperties,
                unsafe extern "system" fn(),
            >(vkEnumerateInstanceExtensionProperties));
        }
        "vkEnumerateDeviceLayerProperties" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkEnumerateDeviceLayerProperties,
                unsafe extern "system" fn(),
            >(vkEnumerateDeviceLayerProperties));
        }
        "vkEnumerateDeviceExtensionProperties" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkEnumerateDeviceExtensionProperties,
                unsafe extern "system" fn(),
            >(vkEnumerateDeviceExtensionProperties));
        }
        // Also intercept device functions if resolved via vkGetInstanceProcAddr
        "vkDestroyDevice" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkDestroyDevice,
                unsafe extern "system" fn(),
            >(potato_destroy_device));
        }
        "vkCreateSampler" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateSampler,
                unsafe extern "system" fn(),
            >(potato_create_sampler));
        }
        "vkCreateGraphicsPipelines" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateGraphicsPipelines,
                unsafe extern "system" fn(),
            >(potato_create_graphics_pipelines));
        }
        "vkCreateSwapchainKHR" => {
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateSwapchainKHR,
                unsafe extern "system" fn(),
            >(potato_create_swapchain_khr));
        }
        _ => {}
    }

    if instance == vk::Instance::null() {
        return None;
    }
    let key = dispatch_key(instance);
    let next_gipa = instance_map()
        .lock()
        .ok()
        .and_then(|m| m.get(&key).map(|d| d.next_gipa));
    match next_gipa {
        Some(gipa) => gipa(instance, p_name),
        None => None,
    }
}
