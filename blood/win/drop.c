// Files and text that are dropped on the window. The library has nothing for this, so Windows is asked here.
// Everything runs on the thread of the window: Windows calls the target while that thread waits for messages.
#include <windows.h>
#include <ole2.h>
#include <shellapi.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static HWND       g_window;     // where the target is registered
static int        g_over;       // something that can be taken is above the window
static char      *g_got;        // what was dropped: 'F' and a path for each line, or 'T' and a text
static size_t     g_len;

static int has(IDataObject *d, CLIPFORMAT f) {
    FORMATETC e = { f, NULL, DVASPECT_CONTENT, -1, TYMED_HGLOBAL };
    return d && IDataObject_QueryGetData(d, &e) == S_OK;
}

static int add(const wchar_t *w, char kind, char end) {
    int n = WideCharToMultiByte(CP_UTF8, 0, w, -1, NULL, 0, NULL, NULL);
    if (n <= 1 || g_len + (size_t)n + 2 > 16u << 20) return 0;
    char *p = realloc(g_got, g_len + (size_t)n + 2);
    if (!p) return 0;
    g_got = p;
    if (g_len == 0) g_got[g_len++] = kind;
    WideCharToMultiByte(CP_UTF8, 0, w, -1, g_got + g_len, n, NULL, NULL);
    g_len += (size_t)n - 1;
    if (end) g_got[g_len++] = end;
    return 1;
}

static void take(IDataObject *d) {
    STGMEDIUM m = { 0 };
    FORMATETC e = { CF_HDROP, NULL, DVASPECT_CONTENT, -1, TYMED_HGLOBAL };
    g_len = 0;
    if (IDataObject_GetData(d, &e, &m) == S_OK) {
        HDROP h = (HDROP)GlobalLock(m.hGlobal);
        if (h) {
            UINT n = DragQueryFileW(h, 0xFFFFFFFFu, NULL, 0);
            for (UINT i = 0; i < n && i < 200; i++) {
                UINT len = DragQueryFileW(h, i, NULL, 0);
                wchar_t *w = calloc((size_t)len + 1, sizeof *w);
                if (w && DragQueryFileW(h, i, w, len + 1)) add(w, 'F', '\n');
                free(w);
            }
            GlobalUnlock(m.hGlobal);
        }
        ReleaseStgMedium(&m);
        return;
    }
    e.cfFormat = CF_UNICODETEXT;
    if (IDataObject_GetData(d, &e, &m) == S_OK) {
        const wchar_t *w = GlobalLock(m.hGlobal);
        size_t max = GlobalSize(m.hGlobal) / sizeof(wchar_t);
        if (w && wcsnlen(w, max) < max) add(w, 'T', 0);
        if (w) GlobalUnlock(m.hGlobal);
        ReleaseStgMedium(&m);
    }
}

static HRESULT STDMETHODCALLTYPE t_query(IDropTarget *t, REFIID id, void **out) {
    if (!out) return E_POINTER;
    if (IsEqualIID(id, &IID_IUnknown) || IsEqualIID(id, &IID_IDropTarget)) { *out = t; return S_OK; }
    *out = NULL;
    return E_NOINTERFACE;
}
// There is one target, for as long as the program runs.
static ULONG STDMETHODCALLTYPE t_add(IDropTarget *t) { (void)t; return 2; }
static ULONG STDMETHODCALLTYPE t_release(IDropTarget *t) { (void)t; return 1; }
static HRESULT STDMETHODCALLTYPE t_enter(IDropTarget *t, IDataObject *d, DWORD keys, POINTL at, DWORD *effect) {
    (void)t; (void)keys; (void)at;
    g_over = has(d, CF_HDROP) || has(d, CF_UNICODETEXT);
    *effect = g_over ? (*effect & DROPEFFECT_COPY ? DROPEFFECT_COPY : *effect & DROPEFFECT_LINK) : DROPEFFECT_NONE;
    return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_move(IDropTarget *t, DWORD keys, POINTL at, DWORD *effect) {
    (void)t; (void)keys; (void)at;
    *effect = g_over ? (*effect & DROPEFFECT_COPY ? DROPEFFECT_COPY : *effect & DROPEFFECT_LINK) : DROPEFFECT_NONE;
    return S_OK;
}
static HRESULT STDMETHODCALLTYPE t_leave(IDropTarget *t) { (void)t; g_over = 0; return S_OK; }
static HRESULT STDMETHODCALLTYPE t_drop(IDropTarget *t, IDataObject *d, DWORD keys, POINTL at, DWORD *effect) {
    t_move(t, keys, at, effect);
    if (g_over && d) take(d);
    g_over = 0;
    return S_OK;
}
static IDropTargetVtbl g_calls = { t_query, t_add, t_release, t_enter, t_move, t_leave, t_drop };
static IDropTarget g_target = { &g_calls };

static BOOL CALLBACK look(HWND h, LPARAM out) {
    wchar_t name[32];
    if (GetClassNameW(h, name, 32) && !wcscmp(name, L"BloodUiWindowClass") && IsWindowVisible(h)) { *(HWND *)out = h; return FALSE; }
    return TRUE;
}

// Begins to take what is dropped on the window of this thread. 1 when it does.
uint64_t ghost_drop_start(void) {
    if (g_window) return 1;
    HWND h = NULL;
    EnumThreadWindows(GetCurrentThreadId(), look, (LPARAM)&h);
    if (!h || FAILED(OleInitialize(NULL))) return 0;
    if (FAILED(RegisterDragDrop(h, &g_target))) { OleUninitialize(); return 0; }
    g_window = h;
    return 1;
}
void ghost_drop_end(void) {
    if (!g_window) return;
    if (IsWindow(g_window)) RevokeDragDrop(g_window);
    OleUninitialize();
    g_window = NULL;
}
// 1 while something is held above the window.
uint64_t ghost_drop_over(void) { return (uint64_t)g_over; }
// How many bytes were dropped. When they fit they are copied and forgotten here.
uint64_t ghost_drop_take(uint8_t *out, size_t cap) {
    size_t n = g_len;
    if (n && out && n <= cap) { memcpy(out, g_got, n); free(g_got); g_got = NULL; g_len = 0; }
    return n;
}
