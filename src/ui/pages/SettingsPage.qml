import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    spacing: 22
    Segmented {
        id: sections
        objectName: "settingsSections"
        currentIndex: app.settingsSection
        onActivated: function (index) { app.settingsSection = index; }
        options: [
            {n: "Roblox", i: "play"},
            {n: "Graphics", i: "gauge"},
            {n: "FastFlags", i: "flag"},
            {n: "Sessions", i: "panels-top-left"},
            {n: "Benchmarks", i: "chart-no-axes-combined"},
            {n: "App", i: "settings"}
        ]
    }
    RobloxPage { app: view.app; visible: app.settingsSection === 0; Layout.fillWidth: true }
    PerformancePage { app: view.app; visible: app.settingsSection === 1; Layout.fillWidth: true }
    FlagsPage { app: view.app; visible: app.settingsSection === 2; Layout.fillWidth: true }
    InstancesPage { app: view.app; visible: app.settingsSection === 3; Layout.fillWidth: true }
    BenchmarksPage { app: view.app; visible: app.settingsSection === 4; Layout.fillWidth: true }
    PreferencesPage { app: view.app; visible: app.settingsSection === 5; Layout.fillWidth: true }
}
