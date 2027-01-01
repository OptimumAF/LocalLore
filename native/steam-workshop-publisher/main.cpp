// Developer-only bridge. The normal player has no path to these operations.
#include <windows.h>
#include <bcrypt.h>

#include <steam/steam_api.h>

#include <array>
#include <chrono>
#include <cstdint>
#include <filesystem>
#include <iostream>
#include <limits>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

namespace {
namespace fs = std::filesystem;
using namespace std::chrono_literals;

constexpr AppId_t app_id = 5780070;
constexpr unsigned max_title_bytes = 512 * 1024;
constexpr auto private_item = k_ERemoteStoragePublishedFileVisibilityPrivate;

class Handle {
public:
    explicit Handle(HANDLE handle) : handle_(handle) {}
    ~Handle() { if (valid()) CloseHandle(handle_); }
    Handle(const Handle&) = delete;
    Handle& operator=(const Handle&) = delete;
    bool valid() const { return handle_ != INVALID_HANDLE_VALUE; }
    HANDLE get() const { return handle_; }
private:
    HANDLE handle_;
};

void require(bool condition, const char* code) {
    if (!condition) throw std::runtime_error(code);
}

std::string utf8(const std::wstring& input) {
    require(!input.empty() && input.size() <= 8192, "InvalidText");
    const int size = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, input.data(),
        static_cast<int>(input.size()), nullptr, 0, nullptr, nullptr);
    require(size > 0, "InvalidText");
    std::string text(size, '\0');
    require(WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, input.data(),
        static_cast<int>(input.size()), text.data(), size, nullptr, nullptr) == size, "InvalidText");
    return text;
}

uint64_t positive_id(const std::wstring& input) {
    require(!input.empty() && input.front() != L'0' && input.size() <= 20, "InvalidId");
    uint64_t number = 0;
    for (const wchar_t ch : input) {
        require(ch >= L'0' && ch <= L'9', "InvalidId");
        const auto digit = static_cast<uint64_t>(ch - L'0');
        require(number <= (std::numeric_limits<uint64_t>::max() - digit) / 10, "InvalidId");
        number = number * 10 + digit;
    }
    return number;
}

void require_plain_directories(fs::path path) {
    require(path.is_absolute() && path.root_name() == L"D:" && path != path.root_path(), "NotOwnedDPath");
    for (; path != path.root_path(); path = path.parent_path()) {
        const DWORD attributes = GetFileAttributesW(path.c_str());
        require(attributes != INVALID_FILE_ATTRIBUTES && (attributes & FILE_ATTRIBUTE_DIRECTORY)
            && !(attributes & FILE_ATTRIBUTE_REPARSE_POINT), "UnsafeStage");
    }
}

fs::path stage_content(const wchar_t* input) {
    const fs::path path(input);
    require(path.is_absolute() && path == path.lexically_normal() && path.has_filename(),
        "NotOwnedDPath");
    const auto content = path / L"content";
    require_plain_directories(content);
    return content;
}

void require_single_title(const fs::path& content) {
    auto next = fs::directory_iterator(content);
    const auto end = fs::directory_iterator();
    require(next != end && next->path().filename() == L"story.locallore-title", "UnexpectedContentFiles");
    require(++next == end, "UnexpectedContentFiles");
}

std::string read_stage_file(HANDLE file) {
    BY_HANDLE_FILE_INFORMATION info{};
    require(GetFileInformationByHandle(file, &info) && info.nNumberOfLinks == 1 &&
        !(info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)),
        "UnsafeTitleFile");
    require(info.nFileSizeHigh == 0 && info.nFileSizeLow > 0 && info.nFileSizeLow <= max_title_bytes,
        "InvalidTitleSize");
    std::string bytes(info.nFileSizeLow, '\0');
    DWORD read = 0;
    require(ReadFile(file, bytes.data(), static_cast<DWORD>(bytes.size()), &read, nullptr) &&
        read == bytes.size(), "TitleReadFailed");

    return bytes;
}

std::string sha256(std::string bytes) {
    BCRYPT_ALG_HANDLE algorithm = nullptr;
    require(BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_SHA256_ALGORITHM, nullptr, 0) == 0, "HashFailed");
    std::array<unsigned char, 32> digest{};
    const auto status = BCryptHash(algorithm, nullptr, 0, reinterpret_cast<PUCHAR>(bytes.data()),
        static_cast<ULONG>(bytes.size()), digest.data(), static_cast<ULONG>(digest.size()));
    BCryptCloseAlgorithmProvider(algorithm, 0);
    require(status == 0, "HashFailed");

    constexpr char digits[] = "0123456789abcdef";
    std::string result;
    result.reserve(64);
    for (const auto byte : digest) {
        result.push_back(digits[byte >> 4]);
        result.push_back(digits[byte & 15]);
    }
    return result;
}

std::string read_metadata(const fs::path& path) {
    const Handle file(CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr,
        OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, nullptr));
    require(file.valid(), "StageMetadataUnavailable");
    return read_stage_file(file.get());
}

// Compare the SDK request with the stager's exact, line-delimited private intent.
// A missing update ID must never silently become a create on the same title bytes.
void check_request(const fs::path& stage, const std::string& digest, const std::string& title,
                   const std::string& description, PublishedFileId_t item) {
    require(title.size() < k_cchPublishedDocumentTitleMax &&
        description.size() < k_cchPublishedDocumentDescriptionMax &&
        title.find_first_of("\r\n") == std::string::npos &&
        description.find_first_of("\r\n") == std::string::npos, "InvalidListingText");
    const auto expected = "locallore-private-workshop-v1\n" + digest + "\n" + std::to_string(app_id)
        + "\n" + std::to_string(item) + "\n" + title + "\n" + description + "\n"
        + sha256(read_metadata(stage / L"item-manifest.json")) + "\n"
        + sha256(read_metadata(stage / L"workshop-item.vdf")) + "\n";
    require(read_metadata(stage / L"publisher-request.txt") == expected, "PrivateStageRequestMismatch");
    require(!fs::exists(stage / L"publisher-journal.jsonl"), "FreshOperationJournalRequired");
}

void write_journal(const Handle& journal, const std::string& line) {
    DWORD written = 0;
    require(WriteFile(journal.get(), line.data(), static_cast<DWORD>(line.size()), &written, nullptr) &&
        written == line.size() && FlushFileBuffers(journal.get()), "JournalWriteFailed");
}

void note(const Handle& journal, const char* phase, PublishedFileId_t item, int result = 0) {
    write_journal(journal, std::string("{\"phase\":\"") + phase + "\",\"item\":\"" + std::to_string(item)
        + "\",\"result\":" + std::to_string(result) + "}\r\n");
}

class SteamSession {
public:
    SteamSession() {
        // No restart call or credential flow. The caller supplies an isolated session.
        require(SteamAPI_InitEx(nullptr) == k_ESteamAPIInitResult_OK, "IsolatedSteamSessionUnavailable");
    }
    ~SteamSession() { SteamAPI_Shutdown(); }
    SteamSession(const SteamSession&) = delete;
    SteamSession& operator=(const SteamSession&) = delete;
};

template<typename Result, typename Progress>
Result wait_for(SteamAPICall_t call, std::chrono::seconds timeout, Progress progress) {
    require(call != k_uAPICallInvalid, "SteamCallRejected");
    const auto deadline = std::chrono::steady_clock::now() + timeout;
    bool failed = false;
    while (std::chrono::steady_clock::now() < deadline) {
        SteamAPI_RunCallbacks();
        if (SteamUtils()->IsAPICallCompleted(call, &failed)) {
            Result result{};
            require(!failed && SteamUtils()->GetAPICallResult(call, &result, sizeof(result),
                Result::k_iCallback, &failed) && !failed, "SteamResultUnavailable");
            return result;
        }
        progress();
        std::this_thread::sleep_for(100ms);
    }
    throw std::runtime_error("SteamOutcomeUnknown");
}

class DetailsQuery {
public:
    explicit DetailsQuery(PublishedFileId_t item) : handle(SteamUGC()->CreateQueryUGCDetailsRequest(&item, 1)) {
        require(handle != k_UGCQueryHandleInvalid, "DetailsQueryRejected");
    }
    ~DetailsQuery() { SteamUGC()->ReleaseQueryUGCRequest(handle); }
    const UGCQueryHandle_t handle;
};

void confirm_private_owner(PublishedFileId_t item, uint64_t expected_user) {
    DetailsQuery query(item);
    const auto response = wait_for<SteamUGCQueryCompleted_t>(
        SteamUGC()->SendQueryUGCRequest(query.handle), 20s, [] {});
    SteamUGCDetails_t details{};
    require(response.m_eResult == k_EResultOK && response.m_handle == query.handle &&
        response.m_unNumResultsReturned == 1 && SteamUGC()->GetQueryUGCResult(query.handle, 0, &details),
        "ItemDetailsUnavailable");
    require(details.m_eResult == k_EResultOK && details.m_nPublishedFileId == item &&
        details.m_nCreatorAppID == app_id && details.m_nConsumerAppID == app_id &&
        details.m_eFileType == k_EWorkshopFileTypeCommunity && details.m_eVisibility == private_item &&
        !details.m_bBanned && details.m_ulSteamIDOwner == expected_user, "PrivateOwnerMismatch");
}

void execute(const fs::path& content, const std::string& title, const std::string& description,
             uint64_t expected_user, PublishedFileId_t existing, const std::string& digest) {
    const SteamSession session;
    require(SteamUtils() && SteamUser() && SteamUGC() && SteamApps() &&
        SteamUtils()->GetAppID() == app_id && SteamApps()->BIsSubscribedApp(app_id) &&
        SteamUser()->BLoggedOn() && SteamUser()->GetSteamID().ConvertToUint64() == expected_user,
        "IsolatedAppEntitlementMismatch");
    if (existing) confirm_private_owner(existing, expected_user);
    const auto journal_path = content.parent_path() / L"publisher-journal.jsonl";
    const Handle journal(CreateFileW(journal_path.c_str(), GENERIC_WRITE, FILE_SHARE_READ,
        nullptr, CREATE_NEW, FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT, nullptr));
    require(journal.valid(), "FreshOperationJournalRequired");
    write_journal(journal, "{\"phase\":\"stage_bound\",\"protocol\":1,\"appId\":"
        + std::to_string(app_id) + ",\"sha256\":\"" + digest + "\",\"item\":\""
        + std::to_string(existing) + "\"}\r\n");
    auto item = existing;
    if (!item) {
        note(journal, "create_requested", 0);
        const auto result = wait_for<CreateItemResult_t>(
            SteamUGC()->CreateItem(app_id, k_EWorkshopFileTypeCommunity), 30s, [] {});
        item = result.m_nPublishedFileId;
        note(journal, "create_result", item, result.m_eResult);
        require(result.m_eResult == k_EResultOK && item != 0, "SteamCreateRejected");
        if (result.m_bUserNeedsToAcceptWorkshopLegalAgreement) {
            note(journal, "agreement_needed", item);
            throw std::runtime_error("WorkshopAgreementNeeded");
        }
    } else {
        note(journal, "verified_update_item", item);
    }
    const auto update = SteamUGC()->StartItemUpdate(app_id, item);
    require(update != k_UGCUpdateHandleInvalid, "UpdateHandleRejected");
    const auto folder = utf8(content.wstring());
    require(SteamUGC()->SetItemVisibility(update, private_item) &&
        SteamUGC()->SetItemTitle(update, title.c_str()) &&
        SteamUGC()->SetItemDescription(update, description.c_str()) &&
        SteamUGC()->SetItemContent(update, folder.c_str()), "ListingSettingsRejected");
    require_single_title(content);
    note(journal, "submit_requested", item);
    uint64 previous = 0;
    const auto result = wait_for<SubmitItemUpdateResult_t>(SteamUGC()->SubmitItemUpdate(update, nullptr), 180s, [&] {
        uint64 transferred = 0, total = 0;
        SteamUGC()->GetItemUpdateProgress(update, &transferred, &total);
        if (transferred != previous) {
            std::cerr << "{\"transferred\":" << transferred << ",\"total\":" << total << "}\n";
            previous = transferred;
        }
    });
    note(journal, "submit_result", result.m_nPublishedFileId, result.m_eResult);
    require(result.m_nPublishedFileId == item && result.m_eResult == k_EResultOK, "SteamSubmitRejected");
    if (result.m_bUserNeedsToAcceptWorkshopLegalAgreement) {
        note(journal, "agreement_needed", item);
        throw std::runtime_error("WorkshopAgreementNeeded");
    }
    confirm_private_owner(item, expected_user);
    note(journal, "verified_private", item);
    std::cout << "{\"protocol\":1,\"appId\":5780070,\"status\":\"private_verified\",\"item\":\"" << item << "\"}\n";
}
} // namespace

int wmain(int argc, wchar_t* argv[]) {
    try {
        if (argc == 2 && std::wstring(argv[1]) == L"--probe") {
            std::cout << "{\"protocol\":1,\"appId\":5780070,\"status\":\"sdk_linked_without_steam\"}\n";
            return 0;
        }
        const std::wstring command = argc > 1 ? argv[1] : L"";
        const bool check = command == L"--check-stage" && (argc == 6 || argc == 7);
        const bool apply = command == L"--apply-private-isolated" && (argc == 7 || argc == 8);
        require(check || apply, "InvalidCommand");
        const auto content = stage_content(argv[2]);
        require_single_title(content);
        const auto title_path = content / L"story.locallore-title";
        const Handle file(CreateFileW(title_path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr,
            OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, nullptr));
        require(file.valid(), "TitleOpenFailed");
        const auto digest = sha256(read_stage_file(file.get()));
        require(digest == utf8(argv[3]), "ReviewedDigestMismatch");
        const auto title = utf8(argv[4]);
        const auto description = utf8(argv[5]);
        const int item_index = check ? 6 : 7;
        const auto item = argc > item_index ? positive_id(argv[item_index]) : 0;
        check_request(content.parent_path(), digest, title, description, item);
        if (check) {
            std::cout << "{\"protocol\":1,\"appId\":5780070,\"status\":\"private_stage_ready\",\"sha256\":\"" << digest << "\"}\n";
        } else {
            execute(content, title, description, positive_id(argv[6]), item, digest);
        }
        return 0;
    } catch (const std::filesystem::filesystem_error&) {
        std::cout << "{\"protocol\":1,\"appId\":5780070,\"status\":\"StageUnavailable\"}\n";
    } catch (const std::runtime_error& error) {
        std::cout << "{\"protocol\":1,\"appId\":5780070,\"status\":\"" << error.what() << "\"}\n";
    }
    return 2;
}
