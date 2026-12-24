---
name: modern-cpp
description: Write safe current C++ with CMake - ownership, views, error returns, warnings, sanitizers, MSVC and Clang differences. Use for C++ code, builds or memory bugs.
---

# C++ with CMake

Look for the standard in use (`CMAKE_CXX_STANDARD`, `/std:`, `-std=`) and which compilers CI runs. C++20 is a safe default for new code. C++23 library parts such as `std::expected` and `std::print` need current compilers, so check them with a small test file.

## Ownership

Say in the type who owns what:

| Meaning | Type |
|---|---|
| Owns it | A value member, `std::vector`, `std::unique_ptr` |
| Uses it during the call | `const T&`, `T&`, `std::span<const T>`, `std::string_view` |
| Uses it, may be absent | `T*`, never deleted through |
| Really shared, no clear last user | `std::shared_ptr`, with `std::weak_ptr` for the way back |

`shared_ptr` everywhere hides lifetimes and creates cycles that never get freed. Begin with values.

No `new` or `delete` outside a resource class. Wrap C handles once:

```cpp
struct HandleCloser { using pointer = HANDLE; void operator()(HANDLE h) const noexcept { ::CloseHandle(h); } };
using unique_handle = std::unique_ptr<void, HandleCloser>;
```

Watch out for functions that fail with `INVALID_HANDLE_VALUE` instead of null, such as `CreateFileW`. In Windows projects that already use WIL, take `wil::unique_hfile` and `wil::unique_handle`.

Write no destructor, copy or move functions if the members clean up after themselves. If you must write one of the five, handle all five, usually by deleting the copies. Mark move operations `noexcept`, or `std::vector` copies when it grows.

## Where memory bugs come from

- **Views that outlive their data.** `std::string_view name = get_name();` dangles when the function returns a `std::string`. Don't store `string_view` or `span` in a class, or return one made from a local. `.data()` of a `string_view` isn't null-terminated.
- **Invalidation.** `push_back` can move all elements of a vector, and every pointer, reference and iterator into it dies. In `v.push_back(v[0])` that's handled, in `auto& a = v[0]; v.push_back(x); use(a);` it isn't.
- **Lambdas** that run later must not capture `[&]` or `this`. Capture values, or a `weak_ptr`. In a coroutine, captures and reference parameters die at the first suspension.
- **Range for over a temporary:** `for (auto& x : get().items())` dangles before C++23.
- **Member order.** Members are initialised in the order of declaration, not of the initialiser list.
- **Signed and unsigned:** `for (size_t i = v.size() - 1; i >= 0; --i)` never ends. Use `std::ssize(v)` or `std::views::reverse`. Compare mixed types with `std::cmp_less`.
- **Uninitialised members.** Give every scalar member a default: `int count = 0;`.
- A base class with virtual functions needs a virtual destructor. Write `override` on every override.

## Errors

Use one way per project. Where exceptions are on: throw for failures, and clean up through destructors. Where they're off or cross a C boundary: `std::expected<T, Error>` (C++23) or the project's own result type, with `[[nodiscard]]`. No exception may leave a destructor, a thread function, or a callback called by C code or the operating system (window procedures included).

## Outdated habits

- `NULL`, `typedef`, `std::bind`, `boost::optional`, macros as constants: `nullptr`, `using`, lambdas, `std::optional`, `constexpr`.
- `std::enable_if`: concepts and `requires`, or `if constexpr`.
- `sprintf` and `stringstream` for formatting: `std::format`.
- `std::thread`: `std::jthread`, which joins and has a stop token. A `std::thread` destroyed while joinable ends the program.
- `std::endl` in loops: `'\n'`.
- `std::regex` in anything that matters for speed.
- `using namespace std;` in headers.
- Modules: only if the project already uses them. `import std;` still depends on compiler and generator.

## CMake

```cmake
cmake_minimum_required(VERSION 3.25)
project(app LANGUAGES CXX)

add_library(core src/parser.cpp)
target_include_directories(core PUBLIC include)
target_compile_features(core PUBLIC cxx_std_20)

if(MSVC)
  target_compile_options(core PRIVATE /W4 /permissive- /utf-8 /Zc:__cplusplus)
else()
  target_compile_options(core PRIVATE -Wall -Wextra -Wpedantic -Wconversion)
endif()

add_executable(app src/main.cpp)
target_link_libraries(app PRIVATE core)
```

- Settings belong to targets. `include_directories`, `link_libraries` and changes to `CMAKE_CXX_FLAGS` are the old way and leak into everything.
- `PUBLIC` for what headers need, `PRIVATE` for the rest.
- With Visual Studio generators the configuration is chosen when building (`cmake --build build --config Release`), and `CMAKE_BUILD_TYPE` is ignored. With Ninja it's the reverse, and without a type you get neither optimisation nor debug info.
- Dependencies: whichever of vcpkg manifest, Conan or `FetchContent` the project has. Pin versions, and for `FetchContent` use a tag or hash.
- Put repeated options in `CMakePresets.json`, and use `cmake --preset name`.
- `unresolved external symbol`: the library isn't linked, a function is declared `const` in one place only, C code without `extern "C"`, or Debug and Release runtimes mixed (`/MD` against `/MDd`).

## MSVC against Clang and GCC

- `/utf-8` is needed, or string literals depend on the machine's code page.
- `windows.h` defines `min` and `max` as macros: define `NOMINMAX` and `WIN32_LEAN_AND_MEAN` for the target.
- `long` has 32 bits on Windows and 64 on Linux. Use `std::int64_t`.
- MSVC accepts missing includes that others reject, since its headers include more. Include what you use.
- `__cplusplus` reports 199711 without `/Zc:__cplusplus`.

## Check

Build with warnings on, then run the tests with sanitizers:

- Clang, GCC: `-fsanitize=address,undefined -fno-omit-frame-pointer -g`. Threads separately: `-fsanitize=thread`.
- MSVC: `/fsanitize=address /Zi`, without `/RTC1` and incremental linking. The test program needs the ASan DLL on its path, so start it from a Developer prompt.

A clean run covers only the code that ran. Give the sanitizer build your real inputs, including broken files. Also build Release once, since many of these bugs show only with optimisation.
