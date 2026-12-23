#include <windows.h>
#include <dwmapi.h>
#include <psapi.h>
#include <shellapi.h>
#include <shlobj.h>
#include <tlhelp32.h>

#include <algorithm>
#include <cctype>
#include <chrono>
#include <filesystem>
#include <fstream>
#include <string>
#include <vector>

#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_browser_process_handler.h"
#include "include/cef_client.h"
#include "include/cef_display_handler.h"
#include "include/cef_life_span_handler.h"
#include "include/cef_load_handler.h"
#include "include/cef_permission_handler.h"
#include "include/cef_request_handler.h"
#include "include/cef_version.h"
#include "include/wrapper/cef_helpers.h"

#ifndef PHOENIX_VERSION
#define PHOENIX_VERSION "0.5.0"
#endif

namespace {

constexpr wchar_t kWindowClass[] = L"PhoenixDiscordCefWindow";
constexpr wchar_t kWindowTitle[] = L"Phoenix Discord";
constexpr wchar_t kDiscordUrl[] = L"https://discord.com/app";
constexpr wchar_t kMutexName[] = L"Local\\PhoenixDiscordCefSingleInstance";
constexpr wchar_t kShowMsgName[] = L"PhoenixDiscordCefShowMsg";

constexpr UINT WM_TRAYICON = WM_APP + 1;
constexpr UINT ID_TRAY_OPEN = 1001;
constexpr UINT ID_TRAY_TRIM = 1002;
constexpr UINT ID_TRAY_HIBERNATE = 1003;
constexpr UINT ID_TRAY_RELOAD = 1004;
constexpr UINT ID_TRAY_LOG = 1005;
constexpr UINT ID_TRAY_QUIT = 1006;

const char* kAllowedDomains[] = {
    "discord.com",
    "discordapp.com",
    "discordapp.net",
    "discord.gg",
    "discord.media",
    "discordstatus.com",
    "discordcdn.com",
    "hcaptcha.com",
    "challenges.cloudflare.com",
    "accounts.google.com",
    "gstatic.com",
    "appleid.apple.com",
    "stripe.com",
};

HWND g_main_hwnd = nullptr;
UINT g_show_msg = 0;
NOTIFYICONDATAW g_nid{};
bool g_hibernated = false;
bool g_quitting = false;
std::filesystem::path g_data_dir;
std::filesystem::path g_log_path;
std::filesystem::path g_bounds_path;
CefRefPtr<CefBrowser> g_browser;
std::chrono::steady_clock::time_point g_start_time;

std::filesystem::path GetDataDir() {
    wchar_t buf[MAX_PATH] = {};
    if (SUCCEEDED(SHGetFolderPathW(nullptr, CSIDL_LOCAL_APPDATA, nullptr, 0, buf))) {
        auto dir = std::filesystem::path(buf) / L"PhoenixDiscord";
        std::error_code ec;
        std::filesystem::create_directories(dir, ec);
        return dir;
    }
    auto tmp = std::filesystem::temp_directory_path() / L"PhoenixDiscord";
    std::error_code ec;
    std::filesystem::create_directories(tmp, ec);
    return tmp;
}

void LogLine(const std::string& msg) {
    std::ofstream out(g_log_path, std::ios::app);
    if (out.is_open()) {
        out << msg << "\n";
    }
}

std::string ToLowerAscii(std::string s) {
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) {
        return static_cast<char>(std::tolower(c));
    });
    return s;
}

bool IsAllowedInApp(const std::string& url) {
    if (url == "about:blank" || url.rfind("data:", 0) == 0 || url.rfind("blob:", 0) == 0) {
        return true;
    }
    std::string rest;
    if (url.rfind("https://", 0) == 0) {
        rest = url.substr(8);
    } else if (url.rfind("http://", 0) == 0) {
        rest = url.substr(7);
    } else {
        return false;
    }
    size_t cut = rest.find_first_of("/?#:");
    std::string host = ToLowerAscii(cut == std::string::npos ? rest : rest.substr(0, cut));
    for (const char* domain : kAllowedDomains) {
        std::string d(domain);
        if (host == d) return true;
        if (host.size() > d.size() + 1 &&
            host.compare(host.size() - d.size(), d.size(), d) == 0 &&
            host[host.size() - d.size() - 1] == '.') {
            return true;
        }
    }
    return false;
}

void OpenExternalUrl(const std::wstring& url) {
    if (url.rfind(L"https://", 0) != 0 && url.rfind(L"http://", 0) != 0) {
        return;
    }
    ShellExecuteW(nullptr, L"open", url.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
}

std::vector<DWORD> CollectDescendantPids(DWORD root_pid) {
    std::vector<std::pair<DWORD, DWORD>> pairs;
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snap == INVALID_HANDLE_VALUE) return {};

    PROCESSENTRY32W entry{};
    entry.dwSize = sizeof(entry);
    if (Process32FirstW(snap, &entry)) {
        do {
            pairs.emplace_back(entry.th32ProcessID, entry.th32ParentProcessID);
        } while (Process32NextW(snap, &entry));
    }
    CloseHandle(snap);

    std::vector<DWORD> result;
    std::vector<DWORD> stack{root_pid};
    while (!stack.empty()) {
        DWORD parent = stack.back();
        stack.pop_back();
        for (const auto& [pid, ppid] : pairs) {
            if (ppid == parent && pid != root_pid &&
                std::find(result.begin(), result.end(), pid) == result.end()) {
                result.push_back(pid);
                stack.push_back(pid);
            }
        }
    }
    return result;
}

double TotalTreeWorkingSetMb(DWORD root_pid) {
    std::vector<DWORD> pids{root_pid};
    auto children = CollectDescendantPids(root_pid);
    pids.insert(pids.end(), children.begin(), children.end());

    double total = 0.0;
    for (DWORD pid : pids) {
        HANDLE h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, FALSE, pid);
        if (h) {
            PROCESS_MEMORY_COUNTERS pmc{};
            if (GetProcessMemoryInfo(h, &pmc, sizeof(pmc))) {
                total += static_cast<double>(pmc.WorkingSetSize) / (1024.0 * 1024.0);
            }
            CloseHandle(h);
        }
    }
    return total;
}

int TrimProcessTreeWorkingSets(DWORD root_pid) {
    std::vector<DWORD> pids{root_pid};
    auto children = CollectDescendantPids(root_pid);
    pids.insert(pids.end(), children.begin(), children.end());

    int trimmed = 0;
    for (DWORD pid : pids) {
        HANDLE h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, FALSE, pid);
        if (h) {
            if (EmptyWorkingSet(h)) {
                ++trimmed;
            }
            CloseHandle(h);
        }
    }
    return trimmed;
}

void SaveWindowBounds(HWND hwnd) {
    if (!hwnd) return;
    WINDOWPLACEMENT wp{};
    wp.length = sizeof(wp);
    if (!GetWindowPlacement(hwnd, &wp)) return;
    RECT rc = wp.rcNormalPosition;
    int w = rc.right - rc.left;
    int h = rc.bottom - rc.top;
    if (w < 640 || h < 480) return;
    bool maximized = (wp.showCmd == SW_SHOWMAXIMIZED);
    std::ofstream out(g_bounds_path, std::ios::trunc);
    if (out.is_open()) {
        out << w << "," << h << "," << rc.left << "," << rc.top << "," << (maximized ? 1 : 0);
    }
}

bool LoadWindowBounds(int& w, int& h, int& x, int& y, bool& maximized) {
    std::ifstream in(g_bounds_path);
    if (!in.is_open()) return false;
    char c1, c2, c3, c4;
    int max_flag = 0;
    if (!(in >> w >> c1 >> h >> c2 >> x >> c3 >> y >> c4 >> max_flag)) return false;
    if (w < 640 || h < 480 || w > 8000 || h > 5000) return false;
    maximized = (max_flag == 1);
    return true;
}

void ApplyWin11DarkChrome(HWND hwnd) {
    BOOL dark = TRUE;
    DwmSetWindowAttribute(hwnd, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &dark, sizeof(dark));
    DWORD round = 2 /* DWMWCP_ROUND */;
    DwmSetWindowAttribute(hwnd, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &round, sizeof(round));
}

void ResizeChildBrowser() {
    if (!g_main_hwnd || !g_browser || !g_browser->GetHost()) return;
    HWND child = g_browser->GetHost()->GetWindowHandle();
    if (!child) return;
    RECT rc{};
    GetClientRect(g_main_hwnd, &rc);
    SetWindowPos(child, nullptr, 0, 0, rc.right - rc.left, rc.bottom - rc.top,
                 SWP_NOZORDER | SWP_NOACTIVATE);
}

void ShowAndRestoreMain() {
    if (g_hibernated && g_browser && g_browser->GetMainFrame()) {
        g_browser->GetMainFrame()->LoadURL(kDiscordUrl);
        g_hibernated = false;
    }
    if (g_main_hwnd) {
        ShowWindow(g_main_hwnd, SW_SHOW);
        if (IsIconic(g_main_hwnd)) {
            ShowWindow(g_main_hwnd, SW_RESTORE);
        }
        SetForegroundWindow(g_main_hwnd);
        ResizeChildBrowser();
    }
}

void AddTrayIcon(HWND hwnd) {
    g_nid = {};
    g_nid.cbSize = sizeof(g_nid);
    g_nid.hWnd = hwnd;
    g_nid.uID = 1;
    g_nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    g_nid.uCallbackMessage = WM_TRAYICON;
    g_nid.hIcon = LoadIconW(GetModuleHandleW(nullptr), MAKEINTRESOURCEW(1));
    if (!g_nid.hIcon) {
        g_nid.hIcon = LoadIconW(nullptr, IDI_APPLICATION);
    }
    wcscpy_s(g_nid.szTip, L"Phoenix Discord (CEF)");
    Shell_NotifyIconW(NIM_ADD, &g_nid);
}

void RemoveTrayIcon() {
    if (g_nid.hWnd) {
        Shell_NotifyIconW(NIM_DELETE, &g_nid);
        g_nid = {};
    }
}

void ShowTrayMenu(HWND hwnd) {
    HMENU menu = CreatePopupMenu();
    AppendMenuW(menu, MF_STRING, ID_TRAY_OPEN, L"Open Phoenix Discord");
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, ID_TRAY_TRIM, L"Gaming Mode: Trim RAM Now");
    AppendMenuW(menu, MF_STRING, ID_TRAY_HIBERNATE, L"Gaming Mode: Hibernate (Near-Zero RAM)");
    AppendMenuW(menu, MF_STRING, ID_TRAY_RELOAD, L"Reload Discord");
    AppendMenuW(menu, MF_STRING, ID_TRAY_LOG, L"Open Startup Log");
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, ID_TRAY_QUIT, L"Quit");

    POINT pt{};
    GetCursorPos(&pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, nullptr);
    DestroyMenu(menu);
}

class PhoenixClient : public CefClient,
                      public CefLifeSpanHandler,
                      public CefDisplayHandler,
                      public CefRequestHandler,
                      public CefLoadHandler,
                      public CefPermissionHandler {
public:
    CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
    CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
    CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
    CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
    CefRefPtr<CefPermissionHandler> GetPermissionHandler() override { return this; }

    void OnAfterCreated(CefRefPtr<CefBrowser> browser) override {
        CEF_REQUIRE_UI_THREAD();
        g_browser = browser;
        ResizeChildBrowser();
    }

    bool DoClose(CefRefPtr<CefBrowser> /*browser*/) override {
        CEF_REQUIRE_UI_THREAD();
        return false;
    }

    void OnBeforeClose(CefRefPtr<CefBrowser> /*browser*/) override {
        CEF_REQUIRE_UI_THREAD();
        g_browser = nullptr;
        CefQuitMessageLoop();
    }

    bool OnBeforePopup(CefRefPtr<CefBrowser> /*browser*/,
                       CefRefPtr<CefFrame> /*frame*/,
                       int /*popup_id*/,
                       const CefString& target_url,
                       const CefString& /*target_frame_name*/,
                       WindowOpenDisposition /*target_disposition*/,
                       bool /*user_gesture*/,
                       const CefPopupFeatures& /*popupFeatures*/,
                       CefWindowInfo& /*windowInfo*/,
                       CefRefPtr<CefClient>& /*client*/,
                       CefBrowserSettings& /*settings*/,
                       CefRefPtr<CefDictionaryValue>& /*extra_info*/,
                       bool* /*no_javascript_access*/) override {
        std::string url = target_url.ToString();
        if (!IsAllowedInApp(url)) {
            OpenExternalUrl(target_url.ToWString());
            return true;
        }
        return false;
    }

    void OnTitleChange(CefRefPtr<CefBrowser> /*browser*/, const CefString& title) override {
        CEF_REQUIRE_UI_THREAD();
        if (!g_main_hwnd) return;
        std::wstring t = title.ToWString();
        if (t.empty() || t == L"about:blank") {
            SetWindowTextW(g_main_hwnd, kWindowTitle);
        } else {
            SetWindowTextW(g_main_hwnd, (t + L" — Phoenix Discord").c_str());
        }
    }

    bool OnBeforeBrowse(CefRefPtr<CefBrowser> /*browser*/,
                        CefRefPtr<CefFrame> frame,
                        CefRefPtr<CefRequest> request,
                        bool /*user_gesture*/,
                        bool /*is_redirect*/) override {
        if (frame->IsMain()) {
            std::string url = request->GetURL().ToString();
            if (!IsAllowedInApp(url)) {
                OpenExternalUrl(request->GetURL().ToWString());
                return true;
            }
        }
        return false;
    }

    void OnLoadEnd(CefRefPtr<CefBrowser> /*browser*/,
                   CefRefPtr<CefFrame> frame,
                   int /*httpStatusCode*/) override {
        static bool logged = false;
        if (!logged && frame->IsMain()) {
            logged = true;
            auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(
                          std::chrono::steady_clock::now() - g_start_time)
                          .count();
            double ram = TotalTreeWorkingSetMb(GetCurrentProcessId());
            char buf[256];
            snprintf(buf, sizeof(buf),
                     "first_page_loaded_ms=%lld total_ram_mb=%.1f url=%s",
                     static_cast<long long>(ms), ram, frame->GetURL().ToString().c_str());
            LogLine(buf);
        }
    }

    bool OnRequestMediaAccessPermission(
        CefRefPtr<CefBrowser> /*browser*/,
        CefRefPtr<CefFrame> /*frame*/,
        const CefString& requesting_origin,
        uint32_t requested_permissions,
        CefRefPtr<CefMediaAccessCallback> callback) override {
        if (IsAllowedInApp(requesting_origin.ToString())) {
            callback->Continue(requested_permissions);
            return true;
        }
        return false;
    }

    IMPLEMENT_REFCOUNTING(PhoenixClient);
};

class PhoenixApp : public CefApp, public CefBrowserProcessHandler {
public:
    CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override { return this; }

    void OnBeforeCommandLineProcessing(const CefString& /*process_type*/,
                                       CefRefPtr<CefCommandLine> cmd) override {
        // Tuned for smooth 60/120fps Discord voice/video with leaner RAM & zero background clutter.
        cmd->AppendSwitch("enable-gpu-rasterization");
        cmd->AppendSwitch("enable-zero-copy");
        cmd->AppendSwitch("disable-background-networking");
        cmd->AppendSwitch("disable-component-update");
        cmd->AppendSwitch("disable-sync");
        cmd->AppendSwitch("disable-extensions");
        cmd->AppendSwitch("disable-default-apps");
        cmd->AppendSwitch("disable-domain-reliability");
        cmd->AppendSwitch("no-first-run");
        cmd->AppendSwitch("no-default-browser-check");
        cmd->AppendSwitch("enable-media-stream");
        cmd->AppendSwitchWithValue("autoplay-policy", "no-user-gesture-required");
        cmd->AppendSwitchWithValue("disk-cache-size", "268435456");
        cmd->AppendSwitchWithValue("js-flags", "--max-old-space-size=512");
        cmd->AppendSwitchWithValue("renderer-process-limit", "2");
    }

    void OnContextInitialized() override {
        CEF_REQUIRE_UI_THREAD();
        if (!g_main_hwnd) return;

        RECT rc{};
        GetClientRect(g_main_hwnd, &rc);

        CefWindowInfo window_info;
        window_info.runtime_style = CEF_RUNTIME_STYLE_ALLOY;
        window_info.SetAsChild(g_main_hwnd, CefRect(0, 0, rc.right - rc.left, rc.bottom - rc.top));

        CefBrowserSettings browser_settings;
        browser_settings.background_color = CefColorSetARGB(255, 18, 18, 20);

        CefRefPtr<PhoenixClient> client(new PhoenixClient());
        CefBrowserHost::CreateBrowser(window_info, client, kDiscordUrl, browser_settings, nullptr, nullptr);
    }

    IMPLEMENT_REFCOUNTING(PhoenixApp);
};

LRESULT CALLBACK MainWndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == g_show_msg && g_show_msg != 0) {
        ShowAndRestoreMain();
        return 0;
    }

    switch (msg) {
        case WM_SIZE:
            ResizeChildBrowser();
            return 0;

        case WM_GETMINMAXINFO: {
            auto* mmi = reinterpret_cast<MINMAXINFO*>(lp);
            mmi->ptMinTrackSize.x = 800;
            mmi->ptMinTrackSize.y = 540;
            return 0;
        }

        case WM_TRAYICON:
            if (lp == WM_LBUTTONUP) {
                ShowAndRestoreMain();
            } else if (lp == WM_RBUTTONUP || lp == WM_CONTEXTMENU) {
                ShowTrayMenu(hwnd);
            }
            return 0;

        case WM_COMMAND:
            switch (LOWORD(wp)) {
                case ID_TRAY_OPEN:
                    ShowAndRestoreMain();
                    break;
                case ID_TRAY_TRIM: {
                    double before = TotalTreeWorkingSetMb(GetCurrentProcessId());
                    int procs = TrimProcessTreeWorkingSets(GetCurrentProcessId());
                    double after = TotalTreeWorkingSetMb(GetCurrentProcessId());
                    char buf[160];
                    snprintf(buf, sizeof(buf), "gaming_trim procs=%d before_mb=%.1f after_mb=%.1f",
                             procs, before, after);
                    LogLine(buf);
                    break;
                }
                case ID_TRAY_HIBERNATE: {
                    SaveWindowBounds(hwnd);
                    ShowWindow(hwnd, SW_HIDE);
                    if (g_browser && g_browser->GetMainFrame()) {
                        g_browser->GetMainFrame()->LoadURL(L"about:blank");
                    }
                    g_hibernated = true;
                    double before = TotalTreeWorkingSetMb(GetCurrentProcessId());
                    int procs = TrimProcessTreeWorkingSets(GetCurrentProcessId());
                    double after = TotalTreeWorkingSetMb(GetCurrentProcessId());
                    char buf[160];
                    snprintf(buf, sizeof(buf), "gaming_hibernate procs=%d before_mb=%.1f after_mb=%.1f",
                             procs, before, after);
                    LogLine(buf);
                    break;
                }
                case ID_TRAY_RELOAD:
                    g_hibernated = false;
                    if (g_browser && g_browser->GetMainFrame()) {
                        g_browser->GetMainFrame()->LoadURL(kDiscordUrl);
                    }
                    break;
                case ID_TRAY_LOG:
                    ShellExecuteW(nullptr, L"open", L"notepad.exe", g_log_path.c_str(), nullptr, SW_SHOWNORMAL);
                    break;
                case ID_TRAY_QUIT:
                    g_quitting = true;
                    SaveWindowBounds(hwnd);
                    RemoveTrayIcon();
                    if (g_browser && g_browser->GetHost()) {
                        g_browser->GetHost()->CloseBrowser(true);
                    } else {
                        DestroyWindow(hwnd);
                    }
                    break;
            }
            return 0;

        case WM_CLOSE:
            if (!g_quitting) {
                SaveWindowBounds(hwnd);
                ShowWindow(hwnd, SW_HIDE);
                // Soft working-set trim on tray hide to free idle RAM for games.
                int procs = TrimProcessTreeWorkingSets(GetCurrentProcessId());
                double after = TotalTreeWorkingSetMb(GetCurrentProcessId());
                char buf[128];
                snprintf(buf, sizeof(buf), "auto_tray_trim procs=%d after_mb=%.1f", procs, after);
                LogLine(buf);
                return 0;
            }
            break;

        case WM_DESTROY:
            RemoveTrayIcon();
            if (!g_browser) {
                CefQuitMessageLoop();
            }
            return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

}  // namespace

int APIENTRY wWinMain(HINSTANCE hInstance, HINSTANCE, LPWSTR, int) {
    g_start_time = std::chrono::steady_clock::now();
    CefMainArgs main_args(hInstance);
    CefRefPtr<PhoenixApp> app(new PhoenixApp());

    // Handle Chromium subprocesses immediately (renderer / GPU / utility / audio).
    int exit_code = CefExecuteProcess(main_args, app, nullptr);
    if (exit_code >= 0) {
        return exit_code;
    }

    g_data_dir = GetDataDir();
    g_log_path = g_data_dir / L"startup.log";
    g_bounds_path = g_data_dir / L"window.state";
    g_show_msg = RegisterWindowMessageW(kShowMsgName);

    HANDLE mutex = CreateMutexW(nullptr, TRUE, kMutexName);
    if (mutex && GetLastError() == ERROR_ALREADY_EXISTS) {
        HWND existing = FindWindowW(kWindowClass, nullptr);
        if (existing) {
            ShowWindow(existing, SW_SHOW);
            ShowWindow(existing, SW_RESTORE);
            SetForegroundWindow(existing);
            if (g_show_msg) PostMessageW(existing, g_show_msg, 0, 0);
        }
        CloseHandle(mutex);
        return 0;
    }

    WNDCLASSEXW wc{};
    wc.cbSize = sizeof(wc);
    wc.lpfnWndProc = MainWndProc;
    wc.hInstance = hInstance;
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hbrBackground = CreateSolidBrush(RGB(18, 18, 20));
    wc.lpszClassName = kWindowClass;
    wc.hIcon = LoadIconW(hInstance, MAKEINTRESOURCEW(1));
    wc.hIconSm = wc.hIcon;
    RegisterClassExW(&wc);

    int w = 1280, h = 820, x = CW_USEDEFAULT, y = CW_USEDEFAULT;
    bool maximized = false;
    LoadWindowBounds(w, h, x, y, maximized);

    g_main_hwnd = CreateWindowExW(
        0, kWindowClass, kWindowTitle,
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        x, y, w, h,
        nullptr, nullptr, hInstance, nullptr);
    if (!g_main_hwnd) {
        if (mutex) CloseHandle(mutex);
        return 1;
    }

    ApplyWin11DarkChrome(g_main_hwnd);
    AddTrayIcon(g_main_hwnd);
    ShowWindow(g_main_hwnd, maximized ? SW_SHOWMAXIMIZED : SW_SHOW);
    UpdateWindow(g_main_hwnd);

    auto profile_dir = g_data_dir / L"cef-profile";
    std::error_code ec;
    std::filesystem::create_directories(profile_dir, ec);

    CefSettings settings;
    settings.no_sandbox = true;
    settings.log_severity = LOGSEVERITY_DISABLE;
    settings.background_color = CefColorSetARGB(255, 18, 18, 20);
    CefString(&settings.root_cache_path).FromWString(profile_dir.wstring());
    CefString(&settings.cache_path).FromWString(profile_dir.wstring());
    CefString(&settings.locale).FromASCII("en-US");

    char init_buf[256];
    snprintf(init_buf, sizeof(init_buf),
             "--- launch v%s --- engine=cef-cpp20 chromium=%d.%d.%d",
             PHOENIX_VERSION,
             cef_version_info(4), cef_version_info(5), cef_version_info(6));
    LogLine(init_buf);

    if (!CefInitialize(main_args, settings, app, nullptr)) {
        LogLine("FATAL: CefInitialize failed");
        MessageBoxW(g_main_hwnd,
                    L"Failed to initialize embedded Chromium (CEF) runtime.\nCheck %LOCALAPPDATA%\\PhoenixDiscord\\startup.log",
                    L"Phoenix Discord Error", MB_OK | MB_ICONERROR);
        RemoveTrayIcon();
        if (mutex) CloseHandle(mutex);
        return 1;
    }

    CefRunMessageLoop();
    g_browser = nullptr;
    CefShutdown();
    RemoveTrayIcon();
    if (mutex) CloseHandle(mutex);
    return 0;
}
