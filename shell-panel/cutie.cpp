// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

#include "cutie.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <ctime>
#include <iterator>

#include "base/json.h"
#include "base/logging.h"
#include "shell/shell_style.h"
#include "ui/embedded_window.h"
#include "ui/painter.h"
#include "ui/theme.h"
#include "ui/window.h"
#include "wm/types.h"
#include "wm/window_manager.h"

namespace cutefish::shell {

static const base::LogCategory cfCutie("cutefish.shell.cutie");

namespace {

// cutie-core's `shell` module, mirrored here: three programs have to agree on these.
constexpr const char *kDaemonBus = "org.cutefish.Cutie";
constexpr const char *kDaemonPath = "/org/cutefish/Cutie/Daemon";
constexpr const char *kMediaInterface = "org.cutefish.Cutie.Media1";
constexpr const char *kUiBus = "org.cutefish.CutieUi";
constexpr const char *kUiPath = "/org/cutefish/Cutie/Ui";
constexpr const char *kUiInterface = "org.cutefish.Cutie.Ui1";
// The settings window, its own program with its own name — which is also what lets it through the
// daemon's gate, where the panel's name would not be enough.
constexpr const char *kSettingsBus = "org.cutefish.CutieSettings";
constexpr const char *kSettingsPath = "/org/cutefish/Cutie/Settings";
constexpr const char *kSettingsInterface = "org.cutefish.Cutie.Settings1";

// The menu bar's height: the notch hangs from the screen's top edge through it, so what it says at
// rest sits where the bar's own text does.
constexpr double kBarHeight = 28;

// Isle's own numbers, taken from the extension rather than judged off a picture: the closed island is
// the notch's 32, with a 16 corner and a 10 shoulder (controller.js PILL_HEIGHT, notch-depth,
// COMPACT_RADIUS, COMPACT_SHOULDER); open it is 600 wide, its header in those same 32, its page 150
// and 20 clear of the bottom (expanded.js EXPANDED_WIDTH, PAGE_HEIGHT, BOTTOM_PADDING); open corners
// are 32 with a 22 shoulder (EXPANDED_RADIUS, EXPANDED_SHOULDER).
constexpr double kRestWidth = 300;
constexpr double kRestHeight = 32;
constexpr double kOpenWidth = 600;
constexpr double kPageHeight = 150;
constexpr double kPageBottom = 20;
constexpr double kOpenHeight = kRestHeight + kPageHeight + kPageBottom;

// The concave flare into the screen's top edge, and the island's lower corners: both grow with the
// island, which is what makes the open one read as the notch grown rather than a card below it.
constexpr double kEarRest = 10;
constexpr double kEarOpen = 22;
constexpr double kRadiusRest = 16;
constexpr double kRadiusOpen = 32;

// The island's own grid. The tabs sit in the notch's 32, as Isle's do in the bar's.
constexpr double kPadX = 20;
constexpr double kStripHeight = 26;
constexpr double kStripY = (kRestHeight - kStripHeight) / 2;
constexpr double kBodyTop = kRestHeight;
constexpr double kPillInset = kEarRest + 14;
constexpr double kPillTimeWidth = 58;

constexpr int kKeptAlerts = 12;
constexpr int kShownAlerts = 4;
constexpr double kIslandShare = 0.35;

const char *const kTabs[] = {"home", "media", "alerts"};
const char *const kTabNames[] = {"Home", "Media", "Alerts"};

bool isTab(const std::string &name)
{
    return std::any_of(std::begin(kTabs), std::end(kTabs),
                       [&name](const char *tab) { return name == tab; });
}

std::string clockText(const char *format)
{
    const std::time_t now = std::time(nullptr);
    std::tm local = {};
    if (!localtime_r(&now, &local))
        return {};
    char text[64] = {};
    return std::strftime(text, sizeof(text), format, &local) > 0 ? text : std::string();
}

} // namespace

CutieView::CutieView(Cutie *notch)
    : m_notch(notch)
{
    // The pill's two halves: the time, and what the notch has to say about itself.
    m_pillTime = addChild<ui::Label>();
    m_pillTime->setWeight(600);
    m_pillTime->setFontFeatures({{"tnum", 1}});
    m_pillMedia = addChild<ui::Label>();
    m_pillMedia->setFontSize(11);
    m_pillMedia->setElide(ui::Label::Elide::Middle);

    for (int i = 0; i < 3; ++i) {
        ui::Label *tab = addChild<ui::Label>(kTabNames[i]);
        tab->setFontSize(11);
        tab->setWeight(600);
        tab->setTextAlignment(ui::Label::TextAlignment::Center);
        tab->setVerticallyCentered(true);
        m_tabs[i] = tab;
    }

    m_headline = addChild<ui::Label>();
    m_headline->setWeight(600);
    m_headline->setElide(ui::Label::Elide::Middle);
    m_detail = addChild<ui::Label>();
    m_detail->setFontSize(12);
    m_detail->setWrap(true);
    m_detail->setMaximumLineCount(2);
    m_status = addChild<ui::Label>();
    m_status->setFontSize(10);
    m_status->setElide(ui::Label::Elide::Middle);
    m_status->setTextAlignment(ui::Label::TextAlignment::Center);

    for (int i = 0; i < kShownAlerts; ++i) {
        ui::Label *line = addChild<ui::Label>();
        line->setFontSize(12);
        line->setMaximumLineCount(1);
        line->setElide(ui::Label::Elide::Middle);
        m_alertLines.push_back(line);
    }
}

CutieView::~CutieView() = default;

CutieView::Metrics CutieView::metricsFor(double share)
{
    const double t = std::clamp(share, 0.0, 1.0);
    Metrics metrics;
    metrics.share = t;
    metrics.width = kRestWidth + (kOpenWidth - kRestWidth) * t;
    metrics.height = kRestHeight + (kOpenHeight - kRestHeight) * t;
    // Isle springs the corners too, not just the box: the flare widens and the lower corners round off
    // as it opens. Each is clamped to what the island's own height can carry, which only bites in the
    // first frames of the morph.
    metrics.ear = std::min(kEarRest + (kEarOpen - kEarRest) * t, metrics.height * 0.34);
    metrics.radius = std::clamp(kRadiusRest + (kRadiusOpen - kRadiusRest) * t, 12.0,
                                metrics.height - metrics.ear - 1);
    return metrics;
}

base::Size CutieView::sizeFor(double share)
{
    const Metrics metrics = metricsFor(share);
    return {int(std::lround(metrics.width)), int(std::lround(metrics.height))};
}

ui::Path CutieView::silhouette(const Metrics &metrics)
{
    // Flat along the screen's top edge, easing out to it through the ears, rounded below. Each ear
    // leaves the top edge horizontally and meets the island's side vertically, which is what makes
    // it concave; the lower corners are the same curve the other way, convex. Quadratics rather than
    // arcs, so no angle convention can turn a shoulder into a bulge.
    const double w = metrics.width;
    const double h = metrics.height;
    const double e = metrics.ear;
    const double r = metrics.radius;

    ui::Path path;
    path.moveTo(0, 0);
    path.lineTo(w, 0);
    path.quadTo(w - e, 0, w - e, e);
    path.lineTo(w - e, h - r);
    path.quadTo(w - e, h, w - e - r, h);
    path.lineTo(e + r, h);
    path.quadTo(e, h, e, h - r);
    path.lineTo(e, e);
    path.quadTo(e, 0, 0, 0);
    path.close();
    return path;
}

ui::Path CutieView::shapeFor(double share)
{
    return silhouette(metricsFor(share));
}

void CutieView::setExpansion(double share)
{
    m_share = std::clamp(share, 0.0, 1.0);
    requestLayout();
}

void CutieView::setGlass(bool glass)
{
    m_glass = glass;
    requestLayout();
}

void CutieView::setDaemonUp(bool up)
{
    m_daemonUp = up;
    requestLayout();
}

void CutieView::setClock(std::string time, std::string date)
{
    m_time = std::move(time);
    m_date = std::move(date);
    requestLayout();
}

void CutieView::setMedia(std::string title, std::string artist, double progress, bool playing)
{
    m_mediaTitle = std::move(title);
    m_mediaArtist = std::move(artist);
    m_progress = std::clamp(progress, 0.0, 1.0);
    m_playing = playing;
    requestLayout();
}

void CutieView::setAlerts(std::vector<CutieAlert> alerts)
{
    m_alerts = std::move(alerts);
    requestLayout();
}

void CutieView::setTab(std::string tab)
{
    if (!isTab(tab) || m_tab == tab)
        return;
    m_tab = std::move(tab);
    requestLayout();
}

int CutieView::activeTab() const
{
    for (int i = 0; i < 3; ++i) {
        if (m_tab == kTabs[i])
            return i;
    }
    return 0;
}

ui::Color CutieView::ink(double opacity) const
{
    const ui::Theme &theme = ui::Theme::current();
    // Pitch black wears white ink whatever the appearance, because there is no material under it to
    // read against; glass wears the theme's text colour, which is already right for its tint.
    const ui::Color base = m_glass ? theme.text : ui::Color::rgb(0xFFFFFF);
    return base.withAlpha(opacity);
}

void CutieView::layout()
{
    const Metrics metrics = metricsFor(m_share);
    const int chosen = activeTab();
    const bool island = m_share > kIslandShare;
    const bool dot = m_playing && !m_mediaTitle.empty();

    // The pill's text gives way to the island's as it opens. The window is resized every frame of
    // the spring, so this runs with the shape rather than after it.
    m_pillTime->setVisible(!island);
    m_pillMedia->setVisible(!island);
    const double right = metrics.width - kPillInset;
    m_pillTime->setGeometry({kPillInset, (kBarHeight - 16) / 2, kPillTimeWidth, 16});
    m_pillTime->setColor(ink(0.95));
    m_pillMedia->setGeometry({kPillInset + kPillTimeWidth + 8, (kBarHeight - 14) / 2,
                              right - dot * 14 - (kPillInset + kPillTimeWidth + 8), 14});
    m_pillMedia->setColor(ink(0.62));
    if (!m_mediaTitle.empty())
        m_pillMedia->setText(m_mediaArtist.empty() ? m_mediaTitle : m_mediaTitle + "  –  " + m_mediaArtist);
    else if (!m_alerts.empty())
        m_pillMedia->setText(std::to_string(m_alerts.size()) + (m_alerts.size() == 1 ? " alert" : " alerts"));
    else
        m_pillMedia->setText(m_daemonUp ? std::string() : "no daemon");

    for (int i = 0; i < 3; ++i) {
        const double cell = (metrics.width - 2 * kPadX) / 3;
        m_tabRects[i] = {kPadX + i * cell + 2, kStripY, cell - 4, kStripHeight};
        m_tabs[i]->setVisible(island);
        m_tabs[i]->setGeometry(m_tabRects[i]);
        m_tabs[i]->setColor(ink(i == chosen ? 1.0 : 0.55));
    }

    m_headline->setVisible(island);
    m_detail->setVisible(island);
    m_status->setVisible(island);
    if (!island)
        return;

    m_headline->setFontSize(m_tab == "home" ? 26 : 18);
    m_headline->setFontFeatures(m_tab == "home" ? std::vector<std::pair<std::string, int>>{{"tnum", 1}}
                                                : std::vector<std::pair<std::string, int>>{});
    m_headline->setGeometry({kPadX, kBodyTop, metrics.width - 2 * kPadX, 32});
    m_headline->setColor(ink(1.0));
    m_detail->setGeometry({kPadX, kBodyTop + 36, metrics.width - 2 * kPadX, 34});
    m_detail->setColor(ink(0.66));
    m_status->setGeometry({kPadX, metrics.height - 26, metrics.width - 2 * kPadX, 16});
    m_status->setColor(ink(0.48));

    if (m_tab == "home") {
        m_headline->setText(m_time);
        m_detail->setText(m_date);
    } else if (m_tab == "media") {
        m_headline->setText(m_mediaTitle.empty() ? "Nothing is playing" : m_mediaTitle);
        m_detail->setText(m_mediaTitle.empty()
                              ? (m_daemonUp ? "No player reached cutied over MPRIS."
                                            : "cutied is not running.")
                              : m_mediaArtist);
    } else {
        m_headline->setText(m_alerts.empty() ? "Nothing needs you"
                                             : (std::to_string(m_alerts.size()) +
                                                (m_alerts.size() == 1 ? " alert" : " alerts")));
        m_detail->setText(m_alerts.empty() ? std::string() : "Click one to clear it.");
    }
    m_status->setText(m_daemonUp ? "cutied · org.cutefish.Cutie" : "cutied is not running · cutie-ui --status");

    m_alertRects.clear();
    const bool showing = m_tab == "alerts";
    for (size_t i = 0; i < m_alertLines.size(); ++i) {
        const bool visible = showing && i < m_alerts.size();
        m_alertLines[i]->setVisible(visible);
        if (!visible)
            continue;
        const CutieAlert &alert = m_alerts[i];
        // The app in front of the summary, so a wall of lines still says who sent each one.
        std::vector<ui::Label::Span> spans;
        if (!alert.app.empty())
            spans.push_back({alert.app, 700, {}, false, false, {}});
        spans.push_back({alert.summary, 0, {}, false, false, {}});
        m_alertLines[i]->setSpans(std::move(spans));
        const double y = kBodyTop + 8 + double(i) * 30;
        m_alertLines[i]->setGeometry({kPadX, y, metrics.width - 2 * kPadX, 26});
        m_alertRects.push_back({kPadX - 6, y - 3, metrics.width - 2 * kPadX + 12, 32});
    }
}

void CutieView::paint(ui::Painter &painter)
{
    const Metrics metrics = metricsFor(m_share);
    const ui::Theme &theme = ui::Theme::current();
    const ui::Path shape = silhouette(metrics);

    // In glass mode the blurred material is already behind this, so the fill only tints it; in
    // Pitch Black the fill is the whole surface, and opaque.
    const ui::Color fill =
        m_glass ? (theme.darkMode ? ui::Color{0x16, 0x16, 0x1b, 0x8c} : ui::Color{0xf7, 0xf7, 0xfa, 0xa6})
                : ui::Color{0x00, 0x00, 0x00, 0xff};
    painter.fillPath(shape, fill);
    // One device pixel, whatever the scale factor.
    painter.strokePath(shape, ink(m_glass ? 0.14 : 0.20), painter.borderWidth(1));

    if (m_share <= kIslandShare) {
        if (m_playing && !m_mediaTitle.empty()) {
            constexpr double d = 6;
            painter.fillEllipse({metrics.width - kPillInset - d, (kBarHeight - d) / 2, d, d},
                                ui::accent::blue.withAlpha(0.9));
        }
        return;
    }

    const int chosen = activeTab();
    painter.fillRoundedRect(m_tabRects[chosen], kStripHeight / 2, ink(0.10));
    painter.drawHorizontalLine(kPadX, kStripY + kStripHeight + 6, metrics.width - 2 * kPadX, ink(0.10),
                               painter.borderWidth(1));

    if (m_tab == "media" && !m_mediaTitle.empty()) {
        // One hairline track, filled to where the song is.
        const ui::RectF track{kPadX, kBodyTop + 78, metrics.width - 2 * kPadX, 3};
        painter.fillRoundedRect(track, 1.5, ink(0.18));
        painter.fillRoundedRect({track.x, track.y, track.width * m_progress, track.height}, 1.5,
                                ui::accent::blue.withAlpha(0.95));
    }

    if (m_tab == "alerts") {
        for (const ui::RectF &rect : m_alertRects)
            painter.fillRoundedRect(rect, 9, ink(0.06));
    }
}

void CutieView::pointerEnter()
{
    if (m_notch)
        m_notch->setOpen(true);
}

void CutieView::pointerLeave()
{
    if (m_notch)
        m_notch->setOpen(false);
}

void CutieView::pointerPress(const ui::PointerEvent &event)
{
    if (!m_notch)
        return;
    if (m_share <= kIslandShare) {
        m_notch->setOpen(true);
        return;
    }
    for (int i = 0; i < 3; ++i) {
        const ui::RectF &rect = m_tabRects[i];
        if (event.position.x >= rect.x && event.position.x <= rect.x + rect.width &&
            event.position.y >= rect.y && event.position.y <= rect.y + rect.height) {
            m_notch->focusTab(kTabs[i]);
            return;
        }
    }
    for (size_t i = 0; i < m_alertRects.size(); ++i) {
        const ui::RectF &rect = m_alertRects[i];
        if (event.position.x >= rect.x && event.position.x <= rect.x + rect.width &&
            event.position.y >= rect.y && event.position.y <= rect.y + rect.height) {
            m_notch->dismissAlert(i);
            return;
        }
    }
}

Cutie::Cutie(Shell *shell, std::string shellConfig)
    : m_shell(shell)
    , m_settings(shellConfig.empty() ? nullptr : std::make_unique<base::Settings>(std::move(shellConfig)))
{
    // Isle's island moves on one spring both ways, `{stiffness: 155, damping: 25}` (spring.js), which
    // is a damping ratio of 1.004 — critically damped, no overshoot — and an angular frequency of
    // √155 ≈ 12.4 per second, which is what `PresenceSpring`'s first field wants. The second is how
    // long it is left to run: Isle stops once it is within a quarter pixel, which for this 170 px of
    // travel is ~0.74 s. Same both ways, as in Isle; a hover answers as quickly as it releases.
    m_openSpring = PresenceSpring{12.4, 740};
    m_closeSpring = PresenceSpring{12.4, 740};
    m_glass = !m_settings || m_settings->boolValue("Cutie/Glass", true);

    buildWindow();

    base::dbus::Connection *bus = m_shell ? m_shell->bus() : nullptr;
    if (bus) {
        publishBus(bus);
        followDaemon(bus);
    } else {
        CF_WARNING(cfCutie) << "No session bus, so the notch can read nothing from cutied";
    }

    m_clock.onTimeout = [this] { tickClock(); };
    m_clock.setInterval(std::chrono::seconds(15));
    m_clock.start();
    refresh();

    // A monitor change moves the notch; a theme change recolours it.
    m_outputsChanged = m_shell->outputsChanged.connect([this] { placeOnOutput(); });
    m_styleChanged = m_shell->styleChanged.connect([this] { refresh(); });
    // Whichever window has the screen decides whether the bar, and the notch with it, is wanted.
    if (wm::WindowManager *manager = m_shell->windowManager()) {
        m_activeWindowChanged = manager->activeWindowChanged.connect(
                [this](wm::Window *) { setCovered(barCovered && barCovered()); });
    }
}

Cutie::~Cutie()
{
    m_clock.stop();
    m_mediaChanged = {};
    m_daemonWatch = {};
    if (base::dbus::Connection *bus = m_shell ? m_shell->bus() : nullptr)
        bus->releaseName(kUiBus);
}

void Cutie::buildWindow()
{
    m_window = std::make_unique<ShellWindow>(m_shell, wm::WindowRole::Panel);
    m_window->setPanelBehavior(wm::PanelBehavior::StayAbove);
    m_window->setFocusPolicy(wm::FocusPolicy::NoFocus);
    // No exclusive zone: the notch lives in the strip the bar already keeps, and never moves the
    // desktop out of its way.

    auto view = std::make_unique<CutieView>(this);
    m_view = view.get();
    m_window->setContentView(std::move(view));
    m_window->setAcceptsInput(true);

    m_presence = std::make_unique<GlassPresenceAnimator>(
            [this] { applyShare(m_presence->state().value); });

    m_share = 0;
    m_window->setSize(CutieView::sizeFor(0));
    placeOnOutput();
    m_window->show();
    applyShare(0, true);
}

void Cutie::publishBus(base::dbus::Connection *bus)
{
    auto object = std::make_unique<base::dbus::Object>(bus, kUiPath, kUiInterface);
    object->addMethod("Show", [this] { showNotch(); });
    object->addMethod("SetOpen", [this](bool open) { setOpen(open); });
    object->addMethod("ShowSettings", [this] { showSettings(); });
    object->addMethod("FocusTab", [this](const std::string &tab) { focusTab(tab); });
    object->addMethod("Notify",
                      [this](const std::string &app, const std::string &summary, const std::string &body) {
                          addAlert(CutieAlert{app, summary, body});
                      });
    object->addMethod("SetMode", [this](const std::string &mode) { setGlassMode(mode != "black"); });
    object->addProperty("Open", [this] { return m_open; }, [this](bool open) { setOpen(open); });
    object->addProperty("Tab", [this] { return m_view ? m_view->tab() : std::string("home"); });
    object->addProperty("Mode", [this] { return std::string(m_glass ? "glass" : "black"); });
    object->addProperty("Daemon", [this] { return m_daemonUp; });

    if (!object->publish() || !bus->requestName(kUiBus, base::dbus::Connection::DoNotQueue)) {
        CF_WARNING(cfCutie) << "Cannot own " << kUiBus << ", so cutie-ui finds no notch";
        return;
    }
    m_busObject = std::move(object);
}

void Cutie::followDaemon(base::dbus::Connection *bus)
{
    m_mediaProxy = std::make_unique<base::dbus::Proxy>(bus, kDaemonBus, kDaemonPath, kMediaInterface);
    // cutied coming and going is the whole difference between an island that says something and one
    // that says it is alone.
    m_daemonWatch = bus->watchName(kDaemonBus, [this](const std::string &owner) {
        m_daemonUp = !owner.empty();
        if (!m_daemonUp) {
            m_mediaTitle.clear();
            m_mediaArtist.clear();
            m_playing = false;
            m_progress = 0;
        }
        refresh();
        if (m_daemonUp)
            readMedia();
    });
    m_mediaChanged = m_mediaProxy->onPropertiesChanged(
            [this](const base::dbus::VariantMap &, const std::vector<std::string> &) {
                if (m_daemonUp)
                    readMedia();
            });
}

void Cutie::readMedia()
{
    if (!m_mediaProxy || !m_daemonUp)
        return;
    const std::optional<std::string> json = m_mediaProxy->property<std::string>("NowPlaying");
    if (!json)
        return;
    const std::optional<base::json::Value> parsed = base::json::Value::parse(*json);
    if (!parsed)
        return;
    const base::json::Value &value = *parsed;
    if (!value["available"].toBool()) {
        m_mediaTitle.clear();
        m_mediaArtist.clear();
        m_playing = false;
        m_progress = 0;
        refresh();
        return;
    }
    m_mediaTitle = value["title"].toString();
    m_mediaArtist = value["artist"].toString();
    m_playing = value["status"].toString() == "Playing";
    // The daemon sampled the position at a moment and gives the rate; at this scale the few seconds
    // since then are invisible, so the bar moves when the song's properties do rather than each tick.
    const double length = value["length_us"].toDouble();
    m_progress = length > 0 ? value["position_us"].toDouble() / length : 0;
    refresh();
}

void Cutie::setGlassMode(bool glass)
{
    if (m_glass == glass)
        return;
    m_glass = glass;
    if (m_settings)
        m_settings->setValue("Cutie/Glass", glass);
    refresh();
    paintGlass(m_share);
}

void Cutie::placeOnOutput()
{
    if (!m_window)
        return;
    const Shell::Output *output = m_shell->output({});
    if (!output)
        return;
    const base::Size size = CutieView::sizeFor(m_share);
    // Symmetric by construction: the left edge is recomputed from the width on every frame, so the
    // island grows out of the middle of the screen instead of creeping right as it opens.
    const int x = output->bounds.x() + (output->bounds.width() - size.width()) / 2;
    m_window->setOutput(output->name);
    m_window->setGeometry(base::Rect(x, output->bounds.y(), size.width(), size.height()));
}

void Cutie::animate(bool open)
{
    if (!m_presence || !m_window->window())
        return;
    ui::Window *window = m_window->window();
    if (open) {
        m_presence->show(window, m_openSpring);
        return;
    }
    m_presence->hide(window, m_closeSpring, [this] { applyShare(0); });
}

void Cutie::applyShare(double share, bool force)
{
    const double t = std::clamp(share, 0.0, 1.0);
    if (!m_window || (t == m_share && !force))
        return;
    m_share = t;
    m_window->setSize(CutieView::sizeFor(t));
    placeOnOutput();
    if (m_view)
        m_view->setExpansion(t);
    paintGlass(t);
}

void Cutie::paintGlass(double share)
{
    if (!m_window)
        return;
    const ui::Theme &theme = ui::Theme::current();
    const base::Size size = CutieView::sizeFor(share);
    const base::Rect whole(0, 0, size.width(), size.height());
    const ui::Path shape = CutieView::shapeFor(share);

    if (!m_glass) {
        // Pitch black: nothing behind it at all, so the blur region goes with the material.
        m_window->setBackgroundBlur(whole, 0, render::GlassParams{}, ui::Path{});
        return;
    }
    // The bar's own material, so the notch is made of the same glass as the strip it hangs from,
    // and follows the active look without a setting of its own.
    render::GlassParams glass =
        componentGlass(ShellComponent::MenubarPanel, render::GlassParams{}, theme.darkMode);
    glass.enabled = true;
    // The lens and its softness arrive with the island rather than switching on at once, which is
    // what makes a spring opening read as one object rather than a popup that grew.
    glass.opacity = float(0.35 + 0.65 * share);
    glass.plainSigma = float(18 + 16 * share);
    m_window->setBackgroundBlur(whole, int(18 + 16 * share), glass, shape);
}

void Cutie::refresh()
{
    if (!m_view)
        return;
    m_view->setGlass(m_glass);
    m_view->setDaemonUp(m_daemonUp);
    m_view->setClock(clockText("%H:%M"), clockText("%A %d %B"));
    m_view->setMedia(m_mediaTitle, m_mediaArtist, m_progress, m_playing);
    m_view->setAlerts(m_alerts);
}

void Cutie::tickClock()
{
    if (m_view)
        m_view->setClock(clockText("%H:%M"), clockText("%A %d %B"));
    if (m_open)
        readMedia();
}

void Cutie::showNotch()
{
    if (barCovered && barCovered()) {
        CF_INFO(cfCutie) << "A fullscreen window has the bar; the notch stays away";
        return;
    }
    if (!m_window->isShown())
        m_window->show();
    setOpen(true);
}

void Cutie::setOpen(bool open)
{
    const bool covered = barCovered && barCovered();
    if (open && covered)
        return;
    if (open == m_open) {
        // Asked to rest while a fullscreen window has the bar: leave, rather than sit over it.
        if (!open && covered && m_window->isShown())
            m_window->hide();
        return;
    }
    m_open = open;
    animate(open);
    if (m_busObject)
        m_busObject->emitSignal("StateChanged", open ? std::string("open") : std::string("resting"));
}

void Cutie::focusTab(const std::string &tab)
{
    if (!isTab(tab) || !m_view)
        return;
    m_view->setTab(tab);
    setOpen(true);
    if (m_busObject)
        m_busObject->emitSignal("StateChanged", std::string("tab ") + tab);
}

void Cutie::showSettings()
{
    // The settings window answers to its own name, `org.cutefish.CutieSettings`, which is also what
    // lets it through the daemon's gate. The compositor runs no program of its own: the name is
    // D-Bus-activatable, so `Raise` either shows the window that exists or has the bus start one.
    base::dbus::Connection *bus = m_shell ? m_shell->bus() : nullptr;
    if (!bus) {
        focusTab("home");
        return;
    }
    // Async, and the one slot kept in a member: this thread runs the whole desktop's event loop, and a
    // call that waits for a process the bus has just started waits for however long that takes. The
    // fallback still happens, only after the answer rather than before the question.
    base::dbus::Proxy settings(bus, kSettingsBus, kSettingsPath, kSettingsInterface);
    m_settingsCall = settings.callAsync("Raise", [this](const base::dbus::Reply &reply) {
        if (!reply.isError())
            return;
        // No package, so no activation file: the island's own page says what the notch can see, and its
        // material is Cutie/Glass in shell.conf (or `SetMode` on the bus).
        CF_WARNING(cfCutie) << "cutie-settings would not raise: " << reply.error().message;
        focusTab("home");
    });
}

void Cutie::addAlert(CutieAlert alert)
{
    m_alerts.insert(m_alerts.begin(), std::move(alert));
    if (int(m_alerts.size()) > kKeptAlerts)
        m_alerts.resize(size_t(kKeptAlerts));
    refresh();
}

void Cutie::dismissAlert(size_t row)
{
    if (row >= m_alerts.size())
        return;
    m_alerts.erase(m_alerts.begin() + long(row));
    refresh();
}

void Cutie::setCovered(bool covered)
{
    if (covered == m_covered)
        return;
    m_covered = covered;
    if (covered) {
        m_open = false;
        if (m_presence)
            m_presence->setNone();
        applyShare(0, true);
        m_window->hide();
        return;
    }
    m_window->show();
    // Back with the bar: the pill is where it should be, not mid-open.
    applyShare(0, true);
}

} // namespace cutefish::shell
