// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
#include "fit.h"

static void check_host_memory(const std::string & path, const llama_model_params & mp, uint32_t context_tokens) {
    constexpr uint64_t host_reserve = 1536ull * 1024 * 1024;
    const auto cp = generation_context_params(context_tokens);
    std::vector<ggml_backend_dev_t> devices;
    uint32_t layers = 0, trained_context = 0, experts = 0;
    // Pinned llama.cpp plans the KV and compute buffers without allocating them
    // or mapping weights. Estimate the same context and backend as generation.
    const auto estimate = common_get_device_memory_data(
        path.c_str(), &mp, &cp, devices, layers, trained_context, experts, GGML_LOG_LEVEL_NONE);
    checkpoint();
    if (context_tokens > trained_context) throw failure("context_unsupported");

    MEMORYSTATUSEX memory{};
    memory.dwLength = sizeof(memory);
    if (!GlobalMemoryStatusEx(&memory)) throw failure("host_memory");
    const auto & host = estimate.back();
    uint64_t required = host.model + host.context + host.compute;
#ifdef LOCALLORE_VULKAN_WORKER
    // A shared device and host allocations draw from the same physical budget.
    for (size_t i = 0; i < devices.size(); ++i) {
        if (ggml_backend_dev_type(devices[i]) == GGML_BACKEND_DEVICE_TYPE_IGPU) {
            const auto & shared = estimate[i];
            required += shared.model + shared.context + shared.compute;
        }
    }
#endif
    const uint64_t free = std::min(memory.ullAvailPhys, memory.ullAvailPageFile);
    if (free <= host_reserve || free - host_reserve < required)
        throw failure("host_memory");
}
