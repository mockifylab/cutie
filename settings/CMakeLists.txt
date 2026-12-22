# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 zickrian
#
# cutie-settings: the notch's own window, drawn with cutefish-toolkit — the desktop's title bar, the
# desktop's theme, the desktop's widgets. Nothing here is a web view or a Qt widget; the same Skia
# canvas the shell paints the notch on is what paints these cards.
#
# The version is read from the workspace's Cargo.toml rather than repeated, because the About page and
# the updater have to agree with the package about which Cutie this is.

cmake_minimum_required(VERSION 3.16)

file(READ "${CMAKE_CURRENT_SOURCE_DIR}/../Cargo.toml" WORKSPACE)
string(REGEX MATCH "version = \"([0-9]+\\.[0-9]+\\.[0-9]+)\"" _ "${WORKSPACE}")
if(NOT CMAKE_MATCH_1)
    message(FATAL_ERROR "no version = \"x.y.z\" in ../Cargo.toml to name this build after")
endif()

project(cutie-settings VERSION "${CMAKE_MATCH_1}" LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_INCLUDE_CURRENT_DIR ON)

find_package(CutefishToolkit REQUIRED)

add_executable(cutie-settings
    src/main.cpp
    src/window.cpp
)

target_compile_definitions(cutie-settings PRIVATE CUTIE_VERSION="${PROJECT_VERSION}")
# LayoutHints is filled a field at a time, which leaves its other fields at their defaults; clang calls
# that out even though naming every one of them at every call site is the worse way to write it.
target_compile_options(cutie-settings PRIVATE -Wall -Wextra -Wno-missing-designated-field-initializers)
target_link_libraries(cutie-settings PRIVATE Cutefish::Toolkit)

install(TARGETS cutie-settings RUNTIME DESTINATION bin)
