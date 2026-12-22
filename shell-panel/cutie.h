// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian
//
// Cutie's notch, as a component of cutefish-compositor. The sources live in the Cutie tree under
// shell-panel/ and are built from src/shell/cutie/ here; CMakeLists.txt beside them says where each
// piece goes and what the shell has to add.

#ifndef CUTEFISH_SHELL_CUTIE_H_
#define CUTEFISH_SHELL_CUTIE_H_

#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "base/dbus.h"
#include "base/geometry.h"
#include "base/settings.h"
#include "base/signal.h"
#include "base/timer.h"
#include "core/look.h"
#include "shell/glass_presence.h"
#include "shell/shell.h"
#include "shell/shell_window.h"
#include "ui/label.h"
#include "ui/path.h"
#include "ui/view.h"

namespace cutefish::shell {

class Cutie;

// An alert the notch was handed: `Notify` on its D-Bus interface, by anything that wants a line in
// the island. The notch keeps them itself; cutied has no list of them.
struct CutieAlert {
    std::string app;
    std::string summary;
    std::string body;
};

// What the notch looks like: the pill that rests in the menu bar, and the island it opens into. It
// holds nothing of its own; Cutie hands in the clock, the song and the alerts, and this paints.
class CutieView : public ui::View
{
public:
    explicit CutieView(Cutie *notch);
    ~CutieView() override;

    // The window size `share` of the way from the resting pill (0) to the open island (1). Centring
    // it on the output is Cutie's job, never this view's.
    static base::Size sizeFor(double share);
    // The same outline the view fills, in window coordinates, for the blur to be cut to.
    static ui::Path shapeFor(double share);

    void setExpansion(double share);
    void setGlass(bool glass);
    void setDaemonUp(bool up);
    void setClock(std::string time, std::string date);
    void setMedia(std::string title, std::string artist, double progress, bool playing);
    void setAlerts(std::vector<CutieAlert> alerts);
    void setTab(std::string tab);

    const std::string &tab() const { return m_tab; }

    bool acceptsPointer() const override { return true; }
    void paint(ui::Painter &painter) override;

protected:
    void layout() override;
    void pointerEnter() override;
    void pointerLeave() override;
    void pointerPress(const ui::PointerEvent &event) override;

private:
    struct Metrics {
        double width = 0;
        double height = 0;
        // The concave flare into the screen's top edge, and the island's lower corners.
        double ear = 0;
        double radius = 0;
        double share = 0;
    };

    static Metrics metricsFor(double share);
    static ui::Path silhouette(const Metrics &metrics);
    int activeTab() const;
    ui::Color ink(double opacity) const;

    Cutie *m_notch;
    ui::Label *m_pillTime = nullptr;
    ui::Label *m_pillMedia = nullptr;
    ui::Label *m_tabs[3] = {nullptr, nullptr, nullptr};
    ui::Label *m_headline = nullptr;
    ui::Label *m_detail = nullptr;
    ui::Label *m_status = nullptr;
    std::vector<ui::Label *> m_alertLines;

    std::string m_time;
    std::string m_date;
    std::string m_mediaTitle;
    std::string m_mediaArtist;
    std::string m_tab = "home";
    std::vector<CutieAlert> m_alerts;
    ui::RectF m_tabRects[3];
    std::vector<ui::RectF> m_alertRects;
    double m_progress = 0;
    double m_share = 0;
    bool m_playing = false;
    bool m_glass = true;
    bool m_daemonUp = false;
};

// The notch as a shell component: one surface attached to the middle of the screen's top edge,
// spoken to over D-Bus as org.cutefish.CutieUi, and reading its song and its status from cutied.
//
// These names mirror cutie-core's `shell` module, which `cutie-ui` and `cutied` read too; change one
// and the other two stop finding this. cutied trusts the name to tell the shell from any program.
class Cutie : public Component
{
public:
    Cutie(Shell *shell, std::string shellConfig);
    ~Cutie() override;

    Cutie(const Cutie &) = delete;
    Cutie &operator=(const Cutie &) = delete;

    void showNotch();
    void setOpen(bool open);
    bool isOpen() const { return m_open; }
    void focusTab(const std::string &tab);
    void showSettings();
    void addAlert(CutieAlert alert);
    void dismissAlert(size_t row);

    // Whether a fullscreen window has the bar; the notch leaves while it does. The shell fills this
    // in, as it does for the OSD.
    std::function<bool()> barCovered;
    void setCovered(bool covered);

private:
    void buildWindow();
    void publishBus(base::dbus::Connection *bus);
    void followDaemon(base::dbus::Connection *bus);
    void readMedia();
    void setGlassMode(bool glass);
    void placeOnOutput();
    void animate(bool open);
    // `force`: lay the pill out again at a share it already has, coming back from hidden.
    void applyShare(double share, bool force = false);
    void paintGlass(double share);
    void refresh();
    void tickClock();

    Shell *m_shell;
    std::unique_ptr<ShellWindow> m_window;
    CutieView *m_view = nullptr;
    // After the window, so it goes first: its animation refers to the window's frames.
    std::unique_ptr<GlassPresenceAnimator> m_presence;
    std::unique_ptr<base::dbus::Object> m_busObject;
    std::unique_ptr<base::dbus::Proxy> m_mediaProxy;
    base::dbus::Match m_mediaChanged;
    base::dbus::NameWatch m_daemonWatch;
    // The `Raise` the gear sends, kept alive for as long as it is unanswered; the call owns its reply.
    base::dbus::PendingCall m_settingsCall;
    std::unique_ptr<base::Settings> m_settings;
    base::Timer m_clock;
    base::Subscription m_outputsChanged;
    base::Subscription m_styleChanged;
    base::Subscription m_activeWindowChanged;

    // A critically damped spring each way, so the island arrives without bouncing.
    PresenceSpring m_openSpring;
    PresenceSpring m_closeSpring;

    std::string m_mediaTitle;
    std::string m_mediaArtist;
    std::vector<CutieAlert> m_alerts;
    double m_progress = 0;
    double m_share = 0;
    bool m_open = false;
    bool m_playing = false;
    bool m_daemonUp = false;
    bool m_glass = true;
    bool m_covered = false;
};

} // namespace cutefish::shell

#endif // CUTEFISH_SHELL_CUTIE_H_
