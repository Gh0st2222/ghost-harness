// For sharp small clips: added to the end of win/drop.c in a copy of `blood`, never in the real one.
// The window then believes that the screen has the scale in TEST_DPI, 144 for 150%.
#include <stdlib.h>
#include <string.h>
static UINT WINAPI my_dpi(HWND h) { (void)h; const char *e = getenv("TEST_DPI"); return e ? (UINT)atoi(e) : 96u; }
__attribute__((constructor)) static void patch(void) {
    char *b = (char *)GetModuleHandleW(NULL); IMAGE_NT_HEADERS *n = (void *)(b + ((IMAGE_DOS_HEADER *)b)->e_lfanew);
    IMAGE_IMPORT_DESCRIPTOR *d = (void *)(b + n->OptionalHeader.DataDirectory[1].VirtualAddress);
    for (; d->Name; d++) { if (!d->OriginalFirstThunk) continue; IMAGE_THUNK_DATA *o = (void *)(b + d->OriginalFirstThunk), *f = (void *)(b + d->FirstThunk);
        for (; o->u1.AddressOfData; o++, f++) { if (o->u1.Ordinal >> 63 || strcmp((char *)((IMAGE_IMPORT_BY_NAME *)(b + o->u1.AddressOfData))->Name, "GetDpiForWindow")) continue;
            DWORD old; VirtualProtect(&f->u1.Function, 8, PAGE_READWRITE, &old); f->u1.Function = (ULONGLONG)(ULONG_PTR)my_dpi; VirtualProtect(&f->u1.Function, 8, old, &old); } }
}
