// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

#pragma once

#include <memory>

namespace cutefish::base::dbus {
class Object;
}

namespace cutefish::ui {
class Application;
class Window;
} // namespace cutefish::ui

namespace cutie {

class SettingsView;

/// Cutie's own window: the desktop's title bar and theme, and the two things worth touching by hand —
/// how the notch is drawn, and which Cutie is installed.
///
/// The window owns `org.cutefish.CutieSettings`. That name is both how the notch raises it and how
/// cutied lets it ask for an install, so a second copy finds the name taken, asks the first to show
/// itself and exits rather than opening a window nobody asked for.
class SettingsWindow
{
public:
    explicit SettingsWindow(cutefish::ui::Application &application);
    ~SettingsWindow();

    /// Takes the bus name. False means another copy already has it — that one was asked to show, and
    /// this process has nothing left to do. True means the window is built and mapped.
    bool takeOwnership();

    /// Maps the window, or brings a mapped one forward.
    void present();

    cutefish::ui::Window *window() const { return m_window.get(); }

private:
    cutefish::ui::Application &m_application;
    std::unique_ptr<cutefish::ui::Window> m_window;
    std::unique_ptr<cutefish::base::dbus::Object> m_object;
    SettingsView *m_view = nullptr;
};

} // namespace cutie
