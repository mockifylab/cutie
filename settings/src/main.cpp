// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

//! `cutie-settings`: the process that owns one settings window.
//!
//! A plain toolkit application — the toolkit connects to the compositor, follows the desktop's theme
//! from cutefish-services, and keeps a session-bus connection the window shares. Everything worth
//! reading and touching lives in window.cpp; this decides only who is allowed to have a window.

#include <cstdio>
#include <cstdlib>
#include <string_view>

#include "ui/application.h"

#include "window.h"

namespace ui = cutefish::ui;

namespace {

constexpr const char *kHelp =
    "cutie-settings: Cutie's own window, drawn with the desktop's widgets.\n\n"
    "Usage: cutie-settings [--version | --help]\n\n"
    "Run without options, which is what the desktop entry and the bus activation do: show the window,\n"
    "or — when another copy already has it — bring that one forward and exit.\n";

} // namespace

int main(int argc, char **argv)
{
    const std::string_view option = argc > 1 ? std::string_view(argv[1]) : std::string_view();
    if (option == "-h" || option == "--help") {
        std::fputs(kHelp, stdout);
        return EXIT_SUCCESS;
    }
    if (option == "--version") {
        std::printf("cutie-settings %s\n", CUTIE_VERSION);
        return EXIT_SUCCESS;
    }

    ui::Application application(argc, argv);
    application.setApplicationId("cutie-settings");

    cutie::SettingsWindow window(application);
    if (!window.takeOwnership())
        return EXIT_SUCCESS; // The other copy was asked to show itself instead.
    window.present();
    return application.run();
}
