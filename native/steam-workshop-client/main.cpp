#include <steam/steam_api.h>

#include <algorithm>
#include <array>
#include <charconv>
#include <chrono>
#include <iostream>
#include <optional>
#include <string_view>
#include <thread>

namespace {

constexpr AppId_t localLoreApp = 5780070;
constexpr uint32 subscriptionLimit = 100;
constexpr uint32 maxWaitSeconds = 120;

enum class Action { ListSubscriptions, Inspect, ResolveInstalled, Download };

struct Request {
    Action action;
    uint64 expectedAccount;
    PublishedFileId_t item = k_PublishedFileIdInvalid;
    uint32 waitSeconds = 30;
};

template <typename Number>
std::optional<Number> positiveNumber(std::string_view text) {
    Number value{};
    const auto result = std::from_chars(text.data(), text.data() + text.size(), value);
    if (result.ec != std::errc{} || result.ptr != text.data() + text.size() || !value
        || text.front() == '0') {
        return std::nullopt;
    }
    return value;
}

std::optional<Request> parse(int argc, char* argv[]) {
    if (argc < 4 || std::string_view(argv[2]) != "--account") return std::nullopt;
    const auto account = positiveNumber<uint64>(argv[3]);
    if (!account || !CSteamID(*account).IsValid() || !CSteamID(*account).BIndividualAccount()) {
        return std::nullopt;
    }

    const std::string_view action(argv[1]);
    if (action == "list-subscribed" && argc == 4) {
        return Request{Action::ListSubscriptions, *account};
    }
    if (argc != 5 && argc != 7) return std::nullopt;
    const auto item = positiveNumber<PublishedFileId_t>(argv[4]);
    if (!item) return std::nullopt;
    if (argc == 5 && action == "inspect") return Request{Action::Inspect, *account, *item};
    if (argc == 5 && action == "resolve-installed") {
        return Request{Action::ResolveInstalled, *account, *item};
    }
    if (action != "download") return std::nullopt;
    Request request{Action::Download, *account, *item};
    if (argc == 7) {
        if (std::string_view(argv[5]) != "--wait-seconds") return std::nullopt;
        const auto seconds = positiveNumber<uint32>(argv[6]);
        if (!seconds || *seconds > maxWaitSeconds) return std::nullopt;
        request.waitSeconds = *seconds;
    }
    return request;
}

void beginReply() {
    std::cout << std::boolalpha << R"({"version":1,"appId":)" << localLoreApp;
}

int fail(std::string_view error, int exitCode = 1) {
    beginReply();
    std::cout << R"(,"status":")" << error << "\"}\n";
    return exitCode;
}

bool hasState(uint32 state, EItemState flag) {
    return (state & static_cast<uint32>(flag)) != 0;
}

bool usableSubscription(uint32 state) {
    return hasState(state, k_EItemStateSubscribed)
        && !hasState(state, k_EItemStateDisabledLocally)
        && !hasState(state, k_EItemStateLegacyItem);
}

bool currentInstall(uint32 state) {
    return usableSubscription(state)
        && hasState(state, k_EItemStateInstalled)
        && !hasState(state, k_EItemStateNeedsUpdate)
        && !hasState(state, k_EItemStateDownloading)
        && !hasState(state, k_EItemStateDownloadPending);
}

struct InstallInfo {
    uint64 bytes = 0;
    uint32 updatedAt = 0;
};

template <typename Workshop>
std::optional<InstallInfo> resolveInstall(Workshop& workshop, PublishedFileId_t item, uint32 state) {
    if (!currentInstall(state)) return std::nullopt;
    InstallInfo info;
    std::array<char, 4096> folder{};
    if (!workshop.GetItemInstallInfo(item, &info.bytes, folder.data(),
                                     static_cast<uint32>(folder.size()), &info.updatedAt)) {
        return std::nullopt;
    }
    // A subscription can change while the client is looking up an installed folder.
    if (!currentInstall(workshop.GetItemState(item))) return std::nullopt;
    return info;
}

struct Subscriptions {
    std::array<PublishedFileId_t, subscriptionLimit> items{};
    uint32 count = 0;
    bool truncated = false;
};

std::optional<Subscriptions> listSubscriptions(ISteamUGC& workshop) {
    Subscriptions list;
    const auto total = workshop.GetNumSubscribedItems();
    const auto limit = std::min(total, subscriptionLimit);
    if (limit != 0) list.count = workshop.GetSubscribedItems(list.items.data(), limit);
    if (list.count > limit) return std::nullopt;
    list.truncated = workshop.GetNumSubscribedItems() > list.count;
    return list;
}

void writeItem(ISteamUGC& workshop, PublishedFileId_t item, uint32 state) {
    std::cout << R"(,"itemId":")" << item << R"(","subscribed":)"
              << hasState(state, k_EItemStateSubscribed)
              << R"(,"disabledLocally":)" << hasState(state, k_EItemStateDisabledLocally)
              << R"(,"legacyItem":)" << hasState(state, k_EItemStateLegacyItem)
              << R"(,"installed":)" << hasState(state, k_EItemStateInstalled)
              << R"(,"needsUpdate":)" << hasState(state, k_EItemStateNeedsUpdate)
              << R"(,"downloading":)" << hasState(state, k_EItemStateDownloading)
              << R"(,"downloadPending":)" << hasState(state, k_EItemStateDownloadPending)
              << R"(,"currentInstall":)" << currentInstall(state);
    uint64 done = 0, total = 0;
    if (workshop.GetItemDownloadInfo(item, &done, &total)) {
        std::cout << R"(,"progress":{"bytesDownloaded":")" << done
                  << R"(","bytesTotal":")" << total << "\"}";
    } else {
        std::cout << R"(,"progress":null)";
    }
}

bool matchesDownload(DownloadItemResult_t result, PublishedFileId_t item) {
    return result.m_unAppID == localLoreApp && result.m_nPublishedFileId == item;
}

class DownloadResult {
public:
    explicit DownloadResult(PublishedFileId_t item)
        : item_(item), callback_(this, &DownloadResult::receive) {}

    std::optional<EResult> outcome;

private:
    void receive(DownloadItemResult_t* result) {
        if (result && !outcome && matchesDownload(*result, item_)) outcome = result->m_eResult;
    }

    PublishedFileId_t item_;
    CCallback<DownloadResult, DownloadItemResult_t> callback_;
};

struct SteamSession {
    ~SteamSession() { SteamAPI_Shutdown(); }
};

int requestDownload(ISteamUGC& workshop, const Request& request) {
    if (!SteamUser()->BLoggedOn()) return fail("steam_offline");
    DownloadResult completion(request.item);
    if (!workshop.DownloadItem(request.item, false)) return fail("download_refused");

    using namespace std::chrono;
    const auto deadline = steady_clock::now() + seconds(request.waitSeconds);
    do {
        SteamAPI_RunCallbacks();
        if (completion.outcome) break;
        std::this_thread::sleep_for(milliseconds(50));
    } while (steady_clock::now() < deadline);

    const uint32 state = workshop.GetItemState(request.item);
    const bool accepted = completion.outcome && *completion.outcome == k_EResultOK;
    beginReply();
    std::cout << R"(,"status":")"
              << (accepted ? "download_completed"
                           : completion.outcome ? "download_failed" : "download_wait_timed_out")
              << R"(","callbackResult":)";
    if (completion.outcome) std::cout << static_cast<int>(*completion.outcome);
    else std::cout << "null";
    writeItem(workshop, request.item, state);
    std::cout << "}\n";
    return accepted ? 0 : 1;
}

int run(const Request& request) {
    if (!SteamAPI_IsSteamRunning()) return fail("steam_unavailable");
    if (SteamAPI_InitEx(nullptr) != k_ESteamAPIInitResult_OK) return fail("steam_unavailable");
    const SteamSession session;
    if (!SteamUtils() || SteamUtils()->GetAppID() != localLoreApp || !SteamUser() || !SteamUGC()) {
        return fail("steam_app_mismatch");
    }
    if (SteamUser()->GetSteamID().ConvertToUint64() != request.expectedAccount) {
        return fail("steam_account_mismatch");
    }
    auto& workshop = *SteamUGC();
    const auto subscriptions = listSubscriptions(workshop);
    if (!subscriptions) return fail("steam_invalid_subscriptions");
    const auto end = subscriptions->items.begin() + subscriptions->count;
    if (request.action == Action::ListSubscriptions) {
        beginReply();
        std::cout << R"(,"status":"ok","truncated":)" << subscriptions->truncated << R"(,"itemIds":[)";
        for (auto it = subscriptions->items.begin(); it != end; ++it) {
            if (it != subscriptions->items.begin()) std::cout << ',';
            std::cout << '"' << *it << '"';
        }
        std::cout << "]}\n";
        return 0;
    }
    if (std::find(subscriptions->items.begin(), end, request.item) == end) {
        return fail(subscriptions->truncated ? "subscription_not_verified" : "item_not_subscribed");
    }
    const auto state = workshop.GetItemState(request.item);
    if (request.action == Action::Inspect) {
        beginReply();
        std::cout << R"(,"status":"ok")";
        writeItem(workshop, request.item, state);
        std::cout << "}\n";
        return 0;
    }
    if (!usableSubscription(state)) {
        return fail("item_not_supported");
    }
    if (request.action == Action::Download) return requestDownload(workshop, request);

    const auto info = resolveInstall(workshop, request.item, state);
    if (!info) return fail("install_not_ready");
    beginReply();
    std::cout << R"(,"status":"installed","itemId":")" << request.item
              << R"(","bytes":")" << info->bytes << R"(","updatedAt":)" << info->updatedAt << "}\n";
    return 0;
}

int probe() {
    DownloadItemResult_t callback{};
    callback.m_unAppID = localLoreApp;
    callback.m_nPublishedFileId = 7;
    if (!matchesDownload(callback, 7) || matchesDownload(callback, 8)) return fail("probe_failed");

    // Exercise resolution against local state changes without constructing a Steam session.
    constexpr uint32 ready = k_EItemStateSubscribed | k_EItemStateInstalled;
    struct OfflineWorkshop {
        uint32 afterLookup;
        bool available = true;
        bool queried = false;
        bool GetItemInstallInfo(PublishedFileId_t, uint64* bytes, char*, uint32, uint32* updatedAt) {
            queried = true;
            if (!available) return false;
            *bytes = 128;
            *updatedAt = 23;
            return true;
        }
        uint32 GetItemState(PublishedFileId_t) const { return afterLookup; }
    };
    OfflineWorkshop stable{ready};
    const auto info = resolveInstall(stable, 7, ready);
    if (!info || info->bytes != 128 || info->updatedAt != 23) return fail("probe_failed");
    OfflineWorkshop unavailable{ready, false};
    if (resolveInstall(unavailable, 7, ready) || !unavailable.queried) return fail("probe_failed");

    constexpr std::array<uint32, 7> rejected = {
        k_EItemStateInstalled, k_EItemStateSubscribed, ready | k_EItemStateDisabledLocally,
        ready | k_EItemStateLegacyItem, ready | k_EItemStateNeedsUpdate,
        ready | k_EItemStateDownloading, ready | k_EItemStateDownloadPending,
    };
    for (const auto stale : rejected) {
        OfflineWorkshop changed{stale};
        if (currentInstall(stale)) return fail("probe_failed");
        if (resolveInstall(changed, 7, stale) || changed.queried) return fail("probe_failed");
        if (resolveInstall(changed, 7, ready) || !changed.queried) return fail("probe_failed");
    }
    callback.m_unAppID = localLoreApp + 1;
    if (matchesDownload(callback, 7)) return fail("probe_failed");
    beginReply();
    std::cout << R"(,"status":"probe_passed","steamInitialized":false})" << '\n';
    return 0;
}

}  // namespace

int main(int argc, char* argv[]) {
    if (argc == 2 && std::string_view(argv[1]) == "probe") return probe();
    const auto request = parse(argc, argv);
    if (!request) return fail("invalid_request", 2);
    return run(*request);
}
