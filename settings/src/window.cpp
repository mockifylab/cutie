// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

//! The window's contents, and the bus traffic behind them.
//!
//! Everything here is the desktop's own: `cutefish-toolkit` draws the title bar and the buttons, the
//! theme supplies the colours, and the values come off the session bus from `cutied`. The window runs
//! no program and writes no file — it asks, and cutied does the work — so closing it changes nothing
//! about whatever is already happening.

#include "window.h"

#include <chrono>
#include <string>
#include <utility>
#include <vector>

#include "base/dbus.h"
#include "ui/application.h"
#include "ui/button.h"
#include "ui/label.h"
#include "ui/layout.h"
#include "ui/painter.h"
#include "ui/progress_bar.h"
#include "ui/scroll_view.h"
#include "ui/segmented_control.h"
#include "ui/switch.h"
#include "ui/theme.h"
#include "ui/view.h"
#include "ui/window.h"
#include "ui/window_header.h"

namespace ui = cutefish::ui;
namespace base = cutefish::base;

#ifndef CUTIE_VERSION
#define CUTIE_VERSION "0.0.0"
#endif

namespace {

// cutie-core's `shell` module, mirrored as the panel mirrors it: three programs have to agree on these.
constexpr const char *kDaemonBus = "org.cutefish.Cutie";
constexpr const char *kDaemonPath = "/org/cutefish/Cutie/Daemon";
constexpr const char *kUpdates1 = "org.cutefish.Cutie.Updates1";
constexpr const char *kPanelBus = "org.cutefish.CutieUi";
constexpr const char *kPanelPath = "/org/cutefish/Cutie/Ui";
constexpr const char *kPanel1 = "org.cutefish.Cutie.Ui1";
constexpr const char *kSettingsBus = "org.cutefish.CutieSettings";
constexpr const char *kSettingsPath = "/org/cutefish/Cutie/Settings";
constexpr const char *kSettings1 = "org.cutefish.Cutie.Settings1";

constexpr double kHeaderHeight = 40;
constexpr double kWidth = 560;
constexpr double kInset = 20; // Isle's pages: 20 px to the sides and the bottom.
constexpr double kCardRadius = 12;
constexpr double kCardPadding = 16;
constexpr double kRowHeight = 58;
constexpr double kTabsHeight = 30;
constexpr double kPreviewHeight = 132;

// The island's own numbers, mirrored from shell-panel/cutie.cpp so the preview below is the shape and
// not a picture of a shape. They are Isle's, read out of its extension's source.
constexpr double kRestWidth = 300;
constexpr double kRestHeight = 32;
constexpr double kOpenWidth = 600;
constexpr double kOpenHeight = 202;
constexpr double kRestEar = 10;
constexpr double kOpenEar = 22;
constexpr double kRestRadius = 16;
constexpr double kOpenRadius = 32;
/// The card is narrower than a screen, and 600 px of island will not lie across it.
constexpr double kShapeScale = 0.42;
/// The two islands and the air between them, which is the width the preview wants.
constexpr double kPreviewWidth = (kRestWidth + kOpenWidth) * kShapeScale + 24;

ui::Color hairline()
{
    const ui::Theme &theme = ui::Theme::current();
    return theme.darkMode ? ui::Color::rgb(0xFFFFFF).withAlpha(0.10) : theme.background.darker(1.12);
}

/// The plate a group of settings sits on: one rounded card, its rows divided by a line that runs the
/// card's whole width, as the desktop's own settings do.
class Card : public ui::Column
{
public:
    Card()
    {
        setMargins({kCardPadding, 0, kCardPadding, 0});
        setSpacing(0);
        setLayoutHints({.fillWidth = true});
    }

protected:
    void paint(ui::Painter &painter) override
    {
        painter.fillRoundedRect(localRect(), kCardRadius, ui::Theme::current().secondBackground);
    }
};

/// The island's outline, hung from `top`: flat along the edge, out through a concave ear on each side,
/// down the sides and around the lower corners. The same seven segments the compositor draws, scaled.
ui::Path island(double left, double top, double width, double height, double ear, double radius)
{
    const double w = width * kShapeScale;
    const double h = height * kShapeScale;
    const double e = ear * kShapeScale;
    const double r = radius * kShapeScale;

    ui::Path path;
    path.moveTo(left, top);
    path.lineTo(left + w, top);
    path.quadTo(left + w - e, top, left + w - e, top + e);
    path.lineTo(left + w - e, top + h - r);
    path.quadTo(left + w - e, top + h, left + w - e - r, top + h);
    path.lineTo(left + e + r, top + h);
    path.quadTo(left + e, top + h, left + e, top + h - r);
    path.lineTo(left + e, top + e);
    path.quadTo(left + e, top, left, top);
    path.close();
    return path;
}

/// The two states of the notch, side by side, in the material the switch above asks for: the setting
/// with something to answer, and the shape where a user can see what "glass" is meant to do.
class IslandPreview : public ui::View
{
public:
    void setGlass(bool glass)
    {
        m_glass = glass;
        requestPaint();
    }

    ui::SizeF sizeHint() const override { return {kPreviewWidth, kPreviewHeight}; }

protected:
    void paint(ui::Painter &painter) override
    {
        const ui::Theme &theme = ui::Theme::current();
        const ui::RectF plate = localRect();
        painter.fillRoundedRect(plate, 10, theme.background.darker(1.55));
        painter.save();
        painter.clipRoundedRect(plate, 10);

        // Two windows on the desk behind, running up past the island's own depth, so glass has
        // something to let through and Pitch Black something to hide.
        painter.fillRoundedRect({plate.width * 0.05, kPreviewHeight * 0.26, plate.width * 0.40,
                                 kPreviewHeight},
                                8, ui::Color{0x3f, 0x4f, 0x6b}.withAlpha(0.9));
        painter.fillRoundedRect({plate.width * 0.52, kPreviewHeight * 0.20, plate.width * 0.46,
                                 kPreviewHeight},
                                8, ui::Color{0x6b, 0x45, 0x53}.withAlpha(0.85));
        // The screen's top edge, which the island hangs from and lies flat against.
        painter.drawHorizontalLine(0, 0.5, plate.width, ui::Color::rgb(0xFFFFFF).withAlpha(0.16));

        const ui::Color ink =
            m_glass ? ui::Color{0x0a, 0x0a, 0x0d}.withAlpha(0.62) : ui::Color{0x00, 0x00, 0x00};
        // Glass shows the desk through the island, so its own edge can stay quiet; pitch black is the
        // same colour as the plate behind it, and only the hairline says where the shape is.
        const ui::Color edge = m_glass ? ui::Color::rgb(0xFFFFFF).withAlpha(0.26)
                                       : ui::Color::rgb(0xFFFFFF).withAlpha(0.38);
        const double gap = 24;
        const double left = (plate.width - kPreviewWidth) / 2;

        const ui::Path resting = island(left, 1, kRestWidth, kRestHeight, kRestEar, kRestRadius);
        painter.fillPath(resting, ink);
        painter.strokePath(resting, edge, 1);
        const double openLeft = left + kRestWidth * kShapeScale + gap;
        const ui::Path expanded =
            island(openLeft, 1, kOpenWidth, kOpenHeight, kOpenEar, kOpenRadius);
        painter.fillPath(expanded, ink);
        painter.strokePath(expanded, edge, 1);
        painter.restore();
    }

private:
    bool m_glass = true;
};

/// One setting: its name, a line about what it does, and whatever answers on the right.
class Row : public ui::Row
{
public:
    Row(std::string title, std::string detail, ui::View *accessory, bool separator)
    {
        setLayoutHints({.fillWidth = true, .preferredHeight = kRowHeight});
        setSpacing(12);

        ui::Column *text = addChild<ui::Column>();
        text->setSpacing(2);
        text->setLayoutHints({.fillWidth = true});
        ui::Label *name = text->addChild<ui::Label>(std::move(title));
        name->setWeight(500);
        const bool hasDetail = !detail.empty();
        m_detail = text->addChild<ui::Label>(std::move(detail));
        m_detail->setFontSize(ui::Theme::current().smallFontSize());
        m_detail->setColor(ui::Theme::current().disabledText);
        m_detail->setWrap(true);
        m_detail->setLayoutHints({.fillWidth = true});
        m_detail->setVisible(hasDetail);
        if (accessory)
            addChild(std::unique_ptr<ui::View>(accessory));
        m_separator = separator;
    }

    /// The line that answers: the version installed, whether cutied runs, nothing at all.
    void setValue(std::string text)
    {
        m_detail->setText(std::move(text));
        m_detail->setVisible(!m_detail->text().empty());
        requestLayout();
    }

protected:
    void paint(ui::Painter &painter) override
    {
        if (m_separator)
            painter.drawHorizontalLine(-kCardPadding, geometry().height - 1,
                                       geometry().width + 2 * kCardPadding, hairline());
    }

private:
    ui::Label *m_detail;
    bool m_separator = false;
};

} // namespace

namespace cutie {

/// The window's body: the title bar, the tabs under it, and one page of cards.
class SettingsView : public ui::Column
{
public:
    explicit SettingsView(base::dbus::Connection *bus)
        : m_bus(bus)
        , m_updates(bus, kDaemonBus, kDaemonPath, kUpdates1)
        , m_panel(bus, kPanelBus, kPanelPath, kPanel1)
        // Its own proxy, because asking for an install is the one call that may wait on a polkit
        // dialog: only this one is patient, and only this one may prompt.
        ,
        m_installer(bus, kDaemonBus, kDaemonPath, kUpdates1)
    {
        m_installer.setTimeout(std::chrono::seconds(600));
        m_installer.setInteractiveAuthorizationAllowed(true);

        // The desktop's own title bar: drag to move, double click to maximize, the three buttons at
        // its start — the same view cutefish-settings and the rest of the shell use.
        ui::WindowHeader *header = addChild<ui::WindowHeader>(kHeaderHeight);
        header->setLayoutHints({.fillWidth = true});
        ui::Label *title = header->setContent<ui::Label>("Cutie");
        title->setWeight(600);
        title->setFontSize(14);
        title->setVerticallyCentered(true);

        ui::SegmentedControl *tabs = addChild<ui::SegmentedControl>(
            std::vector<std::string>{"Notch", "Updates", "About"});
        tabs->setLayoutHints({.fillWidth = true, .preferredHeight = kTabsHeight,
                              .margins = {kInset, 12, kInset, 0}});
        tabs->onCurrentChanged = [this](int page) { selectPage(page); };

        ui::ScrollView *body = addChild<ui::ScrollView>();
        body->setScrollDirections(false, true);
        body->setLayoutHints({.fillWidth = true, .fillHeight = true});
        ui::Column *pages = body->setContent<ui::Column>();
        pages->setMargins({kInset, 14, kInset, kInset});
        pages->setSpacing(0);
        pages->setLayoutHints({.fillWidth = true});

        for (int page = 0; page < 3; ++page) {
            ui::Column *column = new ui::Column();
            column->setSpacing(10);
            column->setLayoutHints({.fillWidth = true});
            pages->addChild(std::unique_ptr<ui::View>(column));
            m_pages.push_back(column);
        }
        buildNotch();
        buildUpdates();
        buildAbout();
        selectPage(0);
    }

    /// The bus is only interesting while it answers, so the window listens rather than polls.
    void follow()
    {
        if (!m_bus)
            return;
        m_updatesChanged = m_updates.onPropertiesChanged(
            [this](const base::dbus::VariantMap &, const std::vector<std::string> &) { refresh(); });
        m_panelWatch = m_bus->watchName(kPanelBus,
                                       [this](const std::string &owner) { setPanelUp(!owner.empty()); });
        m_daemonWatch = m_bus->watchName(kDaemonBus, [this](const std::string &owner) {
            setDaemonUp(!owner.empty());
        });
        refresh();
    }

    /// Pulls the daemon's answers in, once: after a call, and on every property that changed.
    void refresh()
    {
        if (!m_bus)
            return;
        const std::optional<std::string> state = m_updates.property<std::string>("State");
        const std::optional<std::string> latest = m_updates.property<std::string>("Latest");
        const std::optional<std::string> local = m_updates.property<std::string>("Local");
        const std::optional<uint32_t> progress = m_updates.property<uint32_t>("Progress");
        const std::optional<bool> enabled = m_updates.property<bool>("Enabled");
        applyUpdates(state.value_or("off"), latest.value_or(std::string()),
                     local.value_or(CUTIE_VERSION), progress.value_or(0), enabled.value_or(false));

        const std::optional<std::string> mode = m_panel.property<std::string>("Mode");
        if (mode && m_glass) {
            setChecked(*m_glass, *mode != "black");
            m_preview->setGlass(*mode != "black");
        }
    }

private:
    static void setHeading(ui::Column *page, std::string text)
    {
        ui::Label *label = page->addChild<ui::Label>(std::move(text));
        label->setFontSize(15);
        label->setWeight(600);
        label->setLayoutHints({.fillWidth = true, .preferredHeight = 26});
    }

    /// Writes a switch without provoking its own handler, which would ask the bus again.
    static void setChecked(ui::Switch &target, bool on)
    {
        if (target.isChecked() != on)
            target.setChecked(on);
    }

    void selectPage(int page)
    {
        for (size_t index = 0; index < m_pages.size(); ++index)
            m_pages[index]->setVisible(int(index) == page);
        requestPaint();
    }

    void buildNotch()
    {
        ui::Column *page = m_pages[0];
        setHeading(page, "The notch");

        Card *look = page->addChild<Card>();
        m_glass = new ui::Switch();
        m_glass->onToggled = [this](bool on) {
            m_preview->setGlass(on);
            ask(m_panel, "SetMode", "the notch would not change its material",
                on ? "glass" : "black");
        };
        look->addChild(std::unique_ptr<ui::View>(new Row(
            "Glass material", "The notch blurs the desktop behind it. Off, it is pitch black.", m_glass,
            false)));

        Card *shape = page->addChild<Card>();
        shape->addChild(std::unique_ptr<ui::View>(new Row(
            "The shape", "Resting at 300 by 32, open at 600 by 202: the same spring, the same corners, "
                         "the same ears, drawn here at the size of this window.",
            nullptr, true)));
        m_preview = shape->addChild<IslandPreview>();
        m_preview->setLayoutHints({.fillWidth = true});
        m_preview->setGlass(m_glass->isChecked());

        m_panelNote = page->addChild<ui::Label>();
        m_panelNote->setFontSize(ui::Theme::current().smallFontSize());
        m_panelNote->setColor(ui::Theme::current().disabledText);
        m_panelNote->setWrap(true);
        m_panelNote->setLayoutHints({.fillWidth = true});

        Card *preview = page->addChild<Card>();
        ui::Button *open = new ui::Button("Show");
        open->onClicked = [this] {
            ask(m_panel, "Show", "this session's compositor draws no notch");
        };
        ui::Button *collapse = new ui::Button("Collapse");
        collapse->onClicked = [this] {
            ask(m_panel, "SetOpen", "the notch would not collapse", false);
        };
        ui::Row *buttons = new ui::Row();
        buttons->setSpacing(8);
        buttons->addChild(std::unique_ptr<ui::View>(open));
        buttons->addChild(std::unique_ptr<ui::View>(collapse));
        preview->addChild(std::unique_ptr<ui::View>(
            new Row("Preview", "Opens the notch, as a hover or Super+I would.", buttons, false)));
    }

    void buildUpdates()
    {
        ui::Column *page = m_pages[1];
        setHeading(page, "Updates");

        Card *card = page->addChild<Card>();
        m_enabled = new ui::Switch();
        m_enabled->onToggled = [this](bool on) {
            ask(m_updates, "SetEnabled", "cutied would not take that setting", on);
        };
        card->addChild(std::unique_ptr<ui::View>(
            new Row("Check for new versions", "Once a day, and whenever you ask below.", m_enabled, true)));
        m_local = card->addChild<Row>("Installed", CUTIE_VERSION, nullptr, true);
        m_latest = card->addChild<Row>("Newest release", "Nothing looked for yet.", nullptr, false);

        m_state = page->addChild<ui::Label>();
        m_state->setWrap(true);
        m_state->setLayoutHints({.fillWidth = true});
        m_progress = page->addChild<ui::ProgressBar>();
        m_progress->setLayoutHints({.fillWidth = true, .preferredHeight = 6});
        m_progress->setVisible(false);

        Card *doing = page->addChild<Card>();
        m_check = new ui::Button("Check now");
        m_check->onClicked = [this] {
            ask(m_updates, "Check", "cutied could not ask GitHub");
        };
        m_download = new ui::Button("Download");
        m_download->onClicked = [this] {
            ask(m_updates, "Download", "the package would not download");
        };
        m_install = new ui::Button("Install");
        m_install->onClicked = [this] {
            // The one path that ends with a polkit prompt and a root install. cutied runs it; this
            // window only asks, and waits as long as an answer takes.
            m_calls.push_back(m_installer.callAsync(
                "Install", [this](const base::dbus::Reply &reply) {
                    if (reply.isError())
                        refuse("the install was refused: " + reply.error().message);
                    refresh();
                }));
        };
        ui::Row *buttons = new ui::Row();
        buttons->setSpacing(8);
        buttons->addChild(std::unique_ptr<ui::View>(m_check));
        buttons->addChild(std::unique_ptr<ui::View>(m_download));
        buttons->addChild(std::unique_ptr<ui::View>(m_install));
        doing->addChild(std::unique_ptr<ui::View>(
            new Row("Do it by hand", "Download fetches the package and checks its SHA-256. Install asks "
                                      "for your password, installs as root, and restarts cutied.",
                    buttons, false)));
    }

    void buildAbout()
    {
        ui::Column *page = m_pages[2];
        setHeading(page, "About");

        Card *card = page->addChild<Card>();
        card->addChild(std::unique_ptr<ui::View>(new Row(
            "Cutie", "A notch for the Cutefish desktop: music, alerts and calls, a focus timer, "
                     "clipboard history, devices, system cards and an assistant.",
            new ui::Label(CUTIE_VERSION), true)));
        m_daemon = card->addChild<Row>("Background service", "cutied, as org.cutefish.Cutie.", nullptr, true);
        card->addChild(std::unique_ptr<ui::View>(new Row(
            "The notch", "Drawn by a panel built into cutefish-compositor, so it ships with the "
                         "desktop rather than with this package.",
            nullptr, true)));
        card->addChild(std::unique_ptr<ui::View>(
            new Row("Website", "github.com/mockifylab/cutie", nullptr, true)));
        card->addChild(std::unique_ptr<ui::View>(new Row(
            "Licence", "GPL-3.0-or-later. A fork of Isle by zickrian, ported to Cutefish OS.", nullptr,
            false)));
    }

    /// Asks for something whose answer is not the point: the state comes back as properties, so all
    /// that is worth doing here is saying what it said if it refused, and reading it again if it did.
    template<typename... Args>
    void ask(base::dbus::Proxy &proxy, const char *method, const char *refused, const Args &...args)
    {
        m_calls.push_back(proxy.callAsync(
            method,
            [this, refused](const base::dbus::Reply &reply) {
                if (reply.isError())
                    refuse(reply.error().message.empty() ? refused : reply.error().message);
                refresh();
            },
            args...));
    }

    void refuse(const std::string &why)
    {
        m_state->setText(why);
    }

    void applyUpdates(const std::string &state, const std::string &latest, const std::string &local,
                      uint32_t progress, bool enabled)
    {
        setChecked(*m_enabled, enabled);
        m_local->setValue(local);
        std::string newest = "Nothing looked for yet.";
        if (!latest.empty())
            newest = "Version " + latest;
        else if (state == "up-to-date")
            newest = "None newer than " + local + ".";
        else if (state == "checking")
            newest = "Asking GitHub…";
        m_latest->setValue(newest);

        const bool busy = state == "checking" || state == "downloading" || state == "installing";
        m_check->setEnabled(!busy && m_daemonUp);
        m_download->setEnabled(!busy && m_daemonUp && (state == "available" || state == "ready"));
        m_install->setEnabled(!busy && m_daemonUp && state == "ready");
        m_progress->setVisible(state == "downloading");
        if (state == "downloading")
            m_progress->setValue(progress / 100.0);

        static const std::pair<const char *, const char *> words[] = {
            {"off", "Checking is off. Turn it on above, or use Check now."},
            {"checking", "Asking GitHub which release is newest…"},
            {"up-to-date", "This is the newest release."},
            {"available", "A newer Cutie is out."},
            {"downloading", "Downloading the package…"},
            {"ready", "Downloaded and its SHA-256 checked. Install applies it, and cutied restarts."},
            {"installing", "Installing as root, once you have authorized it…"},
            {"installed", "Installed. This window still shows the version it started with."},
            {"failed", "The last attempt failed. See the reason below."},
        };
        for (const auto &known : words)
            if (state == known.first)
                m_state->setText(known.second);
        if (state == "available" && !latest.empty())
            m_state->setText("Cutie " + latest + " is out. Download it, then Install.");
    }

    void setPanelUp(bool up)
    {
        m_preview->setEnabled(up);
        m_panelNote->setText(up ? "The notch answers on org.cutefish.CutieUi, so these switches reach it."
                                : "No notch answers on this session's bus. It is drawn by "
                                  "cutefish-compositor, so that build needs Cutie's panel in it.");
        m_glass->setEnabled(up);
        requestPaint();
    }

    void setDaemonUp(bool up)
    {
        m_daemonUp = up;
        m_daemon->setValue(up ? "cutied is running." : "cutied is not running.");
        refresh();
    }

    base::dbus::Connection *m_bus;
    base::dbus::Proxy m_updates;
    base::dbus::Proxy m_panel;
    base::dbus::Proxy m_installer;
    base::dbus::Match m_updatesChanged;
    base::dbus::NameWatch m_panelWatch;
    base::dbus::NameWatch m_daemonWatch;
    std::vector<base::dbus::PendingCall> m_calls;

    std::vector<ui::Column *> m_pages;
    ui::Switch *m_glass = nullptr;
    IslandPreview *m_preview = nullptr;
    ui::Label *m_panelNote = nullptr;

    ui::Switch *m_enabled = nullptr;
    Row *m_local = nullptr;
    Row *m_latest = nullptr;
    Row *m_daemon = nullptr;
    ui::Label *m_state = nullptr;
    ui::ProgressBar *m_progress = nullptr;
    ui::Button *m_check = nullptr;
    ui::Button *m_download = nullptr;
    ui::Button *m_install = nullptr;
    bool m_daemonUp = false;
};

} // namespace cutie

namespace cutie {

SettingsWindow::SettingsWindow(cutefish::ui::Application &application)
    : m_application(application)
{
    m_window = std::make_unique<ui::Window>();
    m_window->setTitle("Cutie Settings");
    m_window->setMinimumSize({420, 460});
    m_window->resize({kWidth, 500});
    m_window->setRestoresSize("cutie-settings");
    m_window->setBackgroundColor(ui::Theme::current().background);
    m_window->onCloseRequested = [this] { m_application.quit(); };
}

SettingsWindow::~SettingsWindow() = default;

bool SettingsWindow::takeOwnership()
{
    base::dbus::Connection *bus = m_application.sessionBus();
    if (!bus)
        return true; // No session bus: the window still shows what the notch is made of.

    if (!bus->requestName(kSettingsBus, base::dbus::Connection::AllowReplacement)) {
        // Another copy owns the name. Asking it to come forward is what a second click on the desktop
        // entry, or the notch's gear, means; this process has nothing left to add.
        base::dbus::Proxy other(bus, kSettingsBus, kSettingsPath, kSettings1);
        other.setTimeout(std::chrono::seconds(3));
        other.call("Raise"); // Its answer does not matter: either a window comes forward or none does.
        return false;
    }

    m_view = new SettingsView(bus);
    m_window->setContentView(std::unique_ptr<ui::View>(m_view));
    m_object = std::make_unique<base::dbus::Object>(bus, kSettingsPath, kSettings1);
    m_object->addMethod("Raise", [this] { present(); });
    m_object->publish();
    m_view->follow();
    return true;
}

void SettingsWindow::present()
{
    m_window->show();
}

} // namespace cutie
