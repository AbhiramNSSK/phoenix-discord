cmake_minimum_required(VERSION 3.24)
project(phoenix_discord_cef LANGUAGES CXX RC)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

if(NOT DEFINED CEF_ROOT OR NOT EXISTS "${CEF_ROOT}/cmake/FindCEF.cmake")
  message(FATAL_ERROR "CEF_ROOT must point to extracted cef_binary_*_windows64_minimal directory.")
endif()

set(CMAKE_MODULE_PATH ${CMAKE_MODULE_PATH} "${CEF_ROOT}/cmake")
find_package(CEF REQUIRED)

# Build libcef_dll_wrapper using static CRT (/MT) so zero VC++ Redistributable is needed on Windows.
set(USE_SANDBOX OFF CACHE BOOL "" FORCE)
set(CEF_RUNTIME_LIBRARY_FLAG "/MT" CACHE STRING "" FORCE)
add_subdirectory("${CEF_ROOT}/libcef_dll" libcef_dll_wrapper)

add_executable(phoenix-discord WIN32
  src/main.cpp
  src/app.rc
)

# Match CEF's static CRT (/MT) and Win32 Unicode definitions.
set_property(TARGET phoenix-discord PROPERTY MSVC_RUNTIME_LIBRARY "MultiThreaded")
set_property(TARGET libcef_dll_wrapper PROPERTY MSVC_RUNTIME_LIBRARY "MultiThreaded")

target_include_directories(phoenix-discord PRIVATE
  "${CEF_ROOT}"
  "${CMAKE_CURRENT_SOURCE_DIR}/src"
)

target_compile_definitions(phoenix-discord PRIVATE
  UNICODE
  _UNICODE
  WIN32_LEAN_AND_MEAN
  NOMINMAX
  PHOENIX_VERSION="0.5.0"
)

target_link_libraries(phoenix-discord PRIVATE
  "${CEF_LIB_RELEASE}"
  libcef_dll_wrapper
  dwmapi
  psapi
  shell32
  user32
  gdi32
  advapi32
  ole32
)

# Stage all required runtime binaries and minimal en-US locale next to phoenix-discord.exe.
set(CEF_RELEASE_DIR "${CEF_ROOT}/Release")
set(CEF_RESOURCES_DIR "${CEF_ROOT}/Resources")
set(OUT_DIR "$<TARGET_FILE_DIR:phoenix-discord>")

add_custom_command(TARGET phoenix-discord POST_BUILD
  COMMAND ${CMAKE_COMMAND} -E copy_directory "${CEF_RELEASE_DIR}" "${OUT_DIR}"
  COMMAND ${CMAKE_COMMAND} -E copy_if_different "${CEF_RESOURCES_DIR}/icudtl.dat" "${OUT_DIR}/icudtl.dat"
  COMMAND ${CMAKE_COMMAND} -E copy_if_different "${CEF_RESOURCES_DIR}/chrome_100_percent.pak" "${OUT_DIR}/chrome_100_percent.pak"
  COMMAND ${CMAKE_COMMAND} -E copy_if_different "${CEF_RESOURCES_DIR}/chrome_200_percent.pak" "${OUT_DIR}/chrome_200_percent.pak"
  COMMAND ${CMAKE_COMMAND} -E copy_if_different "${CEF_RESOURCES_DIR}/resources.pak" "${OUT_DIR}/resources.pak"
  COMMAND ${CMAKE_COMMAND} -E make_directory "${OUT_DIR}/locales"
  COMMAND ${CMAKE_COMMAND} -E copy_if_different "${CEF_RESOURCES_DIR}/locales/en-US.pak" "${OUT_DIR}/locales/en-US.pak"
  COMMENT "Staging standalone CEF Chromium 150 runtime (en-US minimal)"
)
