#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QQuickStyle>
#include <QJsonDocument>
#include <QJsonObject>
#include <QTimer>
#include <QIcon>
#include <QImage>
#include <QDir>
#include <QElapsedTimer>
#include <QQuickItem>
#include <QPalette>
#include <memory>
#include <cstdio>

using Snapshot = char *(*)(void *);
using Release = void (*)(char *);
using Dispatch = void (*)(void *, const char *, const char *);
using Poll = bool (*)(void *);

class Bridge final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantMap state READ state NOTIFY changed)
public:
    Bridge(void *context, Snapshot snapshot, Release release, Dispatch dispatch, Poll poll)
        : context_(context), snapshot_(snapshot), release_(release), dispatch_(dispatch), poll_(poll) {
        refresh();
        connect(&timer_, &QTimer::timeout, this, [this] { if (poll_(context_) || diagnostics_) refresh(); });
        timer_.setTimerType(Qt::CoarseTimer);
        timer_.start(1000);
    }
    QVariantMap state() const { return state_; }
    Q_INVOKABLE void send(const QString &action, const QString &payload) {
        const auto a = action.toUtf8(), p = payload.toUtf8();
        dispatch_(context_, a.constData(), p.constData());
        refresh();
    }
    Q_INVOKABLE void copy(const QString &text);
    Q_INVOKABLE QString localFile(const QString &url) const { return QUrl(url).toLocalFile(); }
    Q_INVOKABLE void watchDiagnostics(bool enabled) { diagnostics_ = enabled; if (enabled) refresh(); }
    void refresh() {
        char *raw = snapshot_(context_);
        if (!raw) return;
        const auto doc = QJsonDocument::fromJson(QByteArray(raw));
        release_(raw);
        if (doc.isObject()) {
            state_ = doc.object().toVariantMap();
            const auto p = QGuiApplication::palette();
            const auto bg=p.color(QPalette::Window), fg=p.color(QPalette::WindowText);
            QVariantMap palette;
            palette["bg"]=bg.name(); palette["sidebar"]=bg.darker(105).name();
            palette["panel"]=p.color(QPalette::Base).name(); palette["subtle"]=p.color(QPalette::Button).name();
            palette["fg"]=fg.name(); palette["muted"]=p.color(QPalette::PlaceholderText).name();
            palette["accent"]=p.color(QPalette::Highlight).name(); palette["primary"]=p.color(QPalette::Highlight).name();
            palette["edge"]=p.color(QPalette::Mid).name(); palette["hero"]=p.color(QPalette::AlternateBase).name();
            palette["dark"]=bg.lightnessF()<0.5;
            state_["systemPalette"]=palette;
            emit changed();
        }
        const auto config = state_.value("config").toMap();
        const bool quiet = config.value("quiet").toBool() && state_.value("activeCount").toInt() > 0;
        timer_.setInterval(quiet ? 4000 : 1000);
    }
signals:
    void changed();
private:
    void *context_;
    Snapshot snapshot_;
    Release release_;
    Dispatch dispatch_;
    Poll poll_;
    QVariantMap state_;
    QTimer timer_;
    bool diagnostics_ = false;
};
#include <QClipboard>
void Bridge::copy(const QString &text) { QGuiApplication::clipboard()->setText(text); }

static void initialize_resources() { Q_INIT_RESOURCE(resources); }
static QQuickItem *find_item(QQuickItem *item,const QString &name) {
    if(item->objectName()==name) return item;
    for(auto *child:item->childItems()) if(auto *found=find_item(child,name)) return found;
    return nullptr;
}
extern "C" int xylar_ui_run(void *context, Snapshot snapshot, Release release, Dispatch dispatch, Poll poll) {
    QElapsedTimer startup;
    startup.start();
    initialize_resources();
    int argc = 1;
    char name[] = "xylarblox";
    char *argv[] = {name, nullptr};
    QGuiApplication app(argc, argv);
    QGuiApplication::setApplicationName("XylarBlox");
    QGuiApplication::setOrganizationName("Xylar");
    QGuiApplication::setDesktopFileName("io.xylar.XylarBlox");
    QGuiApplication::setWindowIcon(QIcon(":/assets/XylarBloxWHITE.png"));
    QQuickStyle::setStyle("Basic");
    Bridge bridge(context, snapshot, release, dispatch, poll);
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("Backend", &bridge);
    engine.load(QUrl("qrc:/ui/Main.qml"));
    if (engine.rootObjects().isEmpty()) return 2;
    if (qEnvironmentVariableIsSet("XYLARBLOX_PERF_LOG")) {
        auto *window=qobject_cast<QQuickWindow *>(engine.rootObjects().first());
        QObject::connect(window,&QQuickWindow::frameSwapped,&app,[startup]{
            std::fprintf(stderr,"{\"qtFirstFrameMs\":%lld}\n",static_cast<long long>(startup.elapsed()));
        },Qt::SingleShotConnection);
    }
    QTimer::singleShot(0, &bridge, &Bridge::refresh);
    // Optional native smoke tour. Uses a separate storage directory supplied by
    // the test runner and only real UI/backend operations; no fixture UI data.
    if (qEnvironmentVariable("XYLARBLOX_SMOKE") == "tour") {
        auto *root = engine.rootObjects().first();
        auto *window = qobject_cast<QQuickWindow *>(root);
        auto step = std::make_shared<int>(0);
        const QString folder = qEnvironmentVariable("XYLARBLOX_SCREENSHOT_DIR");
        // Every top-level page, then each settings section after the first.
        QList<QPair<int,int>> views;
        const int pages=root->property("pageCount").toInt();
        const int sections=root->property("settingsCount").toInt();
        for(int p=0;p<pages;++p) views.append({p,0});
        for(int s=1;s<sections;++s) views.append({5,s});
        const int count=views.size();
        if (!folder.isEmpty()) QDir().mkpath(folder);
        auto *tour = new QTimer(&app);
        tour->setInterval(260);
        auto show=[root](const QPair<int,int> &v){
            root->setProperty("settingsSection", v.second);
            root->setProperty("page", v.first);
        };
        QObject::connect(tour, &QTimer::timeout, &app, [&, root, window, step, folder, tour, views, count, show] {
            for(auto *label:root->findChildren<QQuickItem *>("buttonLabel")){
                if(label->isVisible()&&label->property("truncated").toBool()){
                    std::fprintf(stderr,"Truncated button label: %s\n",qPrintable(label->property("text").toString()));app.exit(11);return;
                }
            }
            auto item=[window](const char *name){return find_item(window->contentItem(),name);};
            if (*step == 0) {
                if (auto *welcome = root->findChild<QObject *>("welcomeDialog")) {
                    if (!welcome->property("opened").toBool()) { app.exit(4); return; }
                    QMetaObject::invokeMethod(welcome, "reject");
                } else { app.exit(4); return; }
                if (!bridge.state().value("config").toMap().value("setup").toBool()) { app.exit(4); return; }
                show(views[0]);
            } else if (*step <= count) {
                if (window && !folder.isEmpty()) window->grabWindow().save(folder + QString("/dark-%1.png").arg(*step - 1, 2, 10, QChar('0')));
                if (*step < count) show(views[*step]);
            } else if (*step == count+1) {
                // Real QML controls with their real payloads.
                show({5,5});
                if (auto *button = root->findChild<QObject *>("saveSettings")) QMetaObject::invokeMethod(button, "clicked");
                else { app.exit(5); return; }
                if (bridge.state().value("error").toBool()) { app.exit(6); return; }
                bridge.send("settings", "{\"theme\":\"light\"}");
                window->resize(1000,680);
                show(views[0]);
            } else if (*step <= 2*count+1) {
                if (window && !folder.isEmpty()) window->grabWindow().save(folder + QString("/light-%1.png").arg(*step - count - 2, 2, 10, QChar('0')));
                if (*step < 2*count+1) show(views[*step - count - 1]);
            } else {
                tour->stop();
                show(views[0]);
                if(!root->property("clientReady").toBool() && bridge.state().value("os").toString()=="linux"){
                    // Without Roblox, the main button asks before installing
                    // anything; the tour only checks that the review opens.
                    auto *launch=item("homeLaunch");
                    if(!launch){app.exit(14);return;}
                    QMetaObject::invokeMethod(launch,"clicked");
                    auto *setup=root->findChild<QObject *>("setupDialog");
                    if(!setup||bridge.state().value("error").toBool()){app.exit(15);return;}
                    bool deps=!bridge.state().value("runtimeDependencies").toMap().value("flatpak").toBool();
                    if(!deps&&!setup->property("opened").toBool()&&!setup->property("visible").toBool()){app.exit(15);return;}
                    QMetaObject::invokeMethod(setup,"close");
                    if(bridge.state().value("busy").toList().contains("runtimeAction")){app.exit(16);return;}
                }
                show({5,0});
                auto *autoUpdate=item("autoUpdate");
                if(!autoUpdate){app.exit(12);return;}
                autoUpdate->setProperty("checked",false);
                QMetaObject::invokeMethod(autoUpdate,"toggled");
                if(bridge.state().value("config").toMap().value("autoUpdate").toBool()){app.exit(13);return;}
                // Sidebar starts icon-only; the App setting adds labels.
                auto *sidebar=item("sidebar");
                auto *navLabels=item("navLabels");
                if(!sidebar||!navLabels||sidebar->property("labels").toBool()){app.exit(17);return;}
                navLabels->setProperty("checked",true);
                QMetaObject::invokeMethod(navLabels,"toggled");
                if(!bridge.state().value("config").toMap().value("navLabels").toBool()||!sidebar->property("labels").toBool()){app.exit(17);return;}
                auto *place = root->findChild<QObject *>("placeInput");
                auto *editor = root->findChild<QObject *>("flagEditor");
                auto *save = root->findChild<QObject *>("saveFlags");
                if (!place || !editor || !save) { app.exit(7); return; }
                place->setProperty("text", "1818&bad=1");
                QMetaObject::invokeMethod(place, "accepted");
                if (!bridge.state().value("error").toBool()) { app.exit(8); return; }
                editor->setProperty("text", "{\"NotARealFlag\":true}");
                QMetaObject::invokeMethod(save, "clicked");
                if (!bridge.state().value("error").toBool()) { app.exit(9); return; }
                editor->setProperty("text", "{\"DFIntTextureQualityOverride\":1}");
                QMetaObject::invokeMethod(save, "clicked");
                const auto flags = bridge.state().value("config").toMap().value("flags").toMap();
                if (bridge.state().value("error").toBool() || flags.value("DFIntTextureQualityOverride").toInt() != 1) { app.exit(10); return; }
                // Launch panel with a test-only session: measured step, repair note, log.
                show(views[0]);
                auto *panel=item("launchPanel");
                if(!panel){app.exit(18);return;}
                panel->setProperty("session",QVariantMap{{"pid",1},{"active",true},{"label","Opening the Roblox window"},
                    {"step",4},{"steps",5},{"attempt",2},{"error",""},
                    {"log",QVariantList{"[MacOBlox] libMacOBloxShims loaded.","[MacOBlox Hook] -[NSApplication run] entered!"}}});
                panel->setProperty("visible",true);
                auto *bar=item("launchProgress");
                auto *stage=item("launchStage");
                auto *log=item("launchLog");
                if(!bar||!stage||!log||!bar->isVisible()||bar->property("value").toDouble()!=4.0
                   ||stage->property("text").toString()!="Opening the Roblox window"||log->property("count").toInt()!=2){app.exit(18);return;}
                // Captured after page, sidebar and bar animations have settled.
                QTimer::singleShot(900, &app, [&app, window, folder, count] {
                    if (window && !folder.isEmpty()) window->grabWindow().save(folder + "/launch.png");
                    std::fprintf(stderr, "XylarBlox %d-view dark/light UI tour passed\n", count);
                    app.quit();
                });
                return;
            }
            ++*step;
        });
        tour->start();
        return app.exec();
    }
    if (qEnvironmentVariableIsSet("XYLARBLOX_SMOKE")) {
        QTimer::singleShot(1800, &app, [&app, &engine] {
            const QString file = qEnvironmentVariable("XYLARBLOX_SCREENSHOT");
            if (!file.isEmpty()) {
                auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
                if (window && !window->grabWindow().save(file)) { app.exit(3); return; }
            }
            std::fprintf(stderr, "XylarBlox native UI smoke test passed\n");
            app.quit();
        });
    }
    return app.exec();
}
#include "bridge.moc"
