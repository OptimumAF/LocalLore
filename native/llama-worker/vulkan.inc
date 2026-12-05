// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
#include "fit.h"
#include "ggml-backend.h"
#include "llama-ext.h"
#include <array>
#include <filesystem>

static ggml_backend_dev_t running_device = nullptr;

static llama_context_params vulkan_context_params(uint32_t context_tokens) {
    auto cp = llama_context_default_params();
    cp.n_ctx = context_tokens;
    cp.n_batch = 512;
    cp.n_ubatch = 512;
    cp.n_threads = 4;
    cp.n_threads_batch = 4;
    cp.offload_kqv = true;
    cp.op_offload = true;
    cp.no_perf = true;
    return cp;
}

struct VulkanOffload {
    std::array<ggml_backend_dev_t, 2> devices{};
    std::vector<float> tensor_split = std::vector<float>(llama_max_devices());
    std::vector<llama_model_tensor_buft_override> overrides =
        std::vector<llama_model_tensor_buft_override>(llama_max_tensor_buft_overrides());
    json details;
};

static VulkanOffload fit_vulkan(const std::string & path, llama_model_params & params, uint32_t context_tokens) {
    constexpr size_t mib = 1024 * 1024;
    constexpr size_t device_reserve = 256 * mib;
    constexpr size_t host_reserve = 1536 * mib;
    MEMORYSTATUSEX host{};
    host.dwLength = sizeof(host);
    if (!GlobalMemoryStatusEx(&host)) throw failure("offload_memory");
    const auto model_bytes = std::filesystem::file_size(std::filesystem::u8path(path));
    const auto host_free = std::min(host.ullAvailPhys, host.ullAvailPageFile);
    const auto registry = ggml_backend_reg_by_name("Vulkan");
    if (!registry) throw failure("offload_unavailable");

    for (size_t i = 0; i < ggml_backend_reg_dev_count(registry); ++i) {
        checkpoint();
        VulkanOffload candidate;
        candidate.devices[0] = ggml_backend_reg_dev_get(registry, i);
        ggml_backend_dev_props props{};
        ggml_backend_dev_get_props(candidate.devices[0], &props);
        const bool shared = props.type == GGML_BACKEND_DEVICE_TYPE_IGPU;
        if (!shared && props.type != GGML_BACKEND_DEVICE_TYPE_GPU) continue;
        // The same physical pages back CPU allocations and the integrated device.
        // Leave room for the mapped model and Windows before using its heap budget.
        if (host_free <= host_reserve || (shared && host_free - host_reserve <= model_bytes)) continue;
        const size_t usable = shared
            ? std::min<uint64_t>(props.memory_free, host_free - host_reserve - model_bytes)
            : props.memory_free;
        if (usable <= device_reserve) continue;

        auto mp = params;
        auto cp = vulkan_context_params(context_tokens);
        mp.devices = candidate.devices.data();
        // llama.cpp estimates the weights, KV and graph buffers together at the
        // actual play context, and fits partial layer offload when full won't fit.
        size_t reserve = props.memory_free - usable + device_reserve;
        const auto result = common_fit_params(path.c_str(), &mp, &cp,
            candidate.tensor_split.data(), candidate.overrides.data(), &reserve, cp.n_ctx,
            nullptr, GGML_LOG_LEVEL_NONE);
        if (result != COMMON_PARAMS_FIT_STATUS_SUCCESS || mp.n_gpu_layers == 0) continue;
        std::string description = props.description ? props.description : "";
        if (description.empty() || description.size() > 192) continue;
        params.n_gpu_layers = mp.n_gpu_layers;
        candidate.details = {{"device", description}, {"shared", shared},
            {"free_bytes", props.memory_free}, {"total_bytes", props.memory_total}};
        return candidate;
    }
    throw failure("offload_memory");
}
