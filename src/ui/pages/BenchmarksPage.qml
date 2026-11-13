import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property var runs: app.cfg.benchmarks || []
    spacing: 18
    Connections {
        target: app
        function onFilePicked(operation, path) {
            if (operation === "benchmarkPath")
                benchmarkPath.text = path;
        }
    }

    XCard {
        Layout.fillWidth: true
        padding: 20
        XLabel {
            text: "Import a capture"
            color: Theme.fg
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        XLabel {
            Layout.fillWidth: true
            text: "Record frame times with PresentMon or MangoHud, then import the CSV. Average FPS and 1% lows are calculated from the real frames (at least 60)."
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            XField {
                id: benchmarkName
                Layout.preferredWidth: 240
                placeholderText: "Name, e.g. Performance run 1"
                maximumLength: 100
            }
            XField {
                id: benchmarkConditions
                Layout.fillWidth: true
                placeholderText: "Conditions: GPU, driver, game, resolution, duration"
                maximumLength: 1024
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            XField {
                id: benchmarkPath
                Layout.fillWidth: true
                placeholderText: "Frame-time CSV file"
            }
            XButton {
                text: "Browse"
                iconName: "folder-open"
                onClicked: app.pick("benchmarkPath", false)
            }
            XButton {
                text: "Import"
                iconName: "plus"
                primary: true
                enabled: benchmarkPath.text.length > 0 && benchmarkName.text.length > 0 && benchmarkConditions.text.length >= 10
                onClicked: app.send("importBenchmark", {
                                        path: benchmarkPath.text,
                                        name: benchmarkName.text,
                                        conditions: benchmarkConditions.text
                                    })
            }
        }
    }
    XCard {
        visible: view.runs.length > 0
        Layout.fillWidth: true
        padding: 8
        spacing: 0
        Repeater {
            model: view.runs
            delegate: Item {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                implicitHeight: runRow.implicitHeight + 24
                Rectangle {
                    visible: index > 0
                    x: 12
                    width: parent.width - 24
                    height: 1
                    color: Theme.line
                }
                RowLayout {
                    id: runRow
                    x: 12
                    y: 12
                    width: parent.width - 24
                    spacing: 16
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        XLabel {
                            text: modelData.name
                            color: Theme.fg
                            font.weight: Font.DemiBold
                        }
                        XLabel {
                            text: modelData.conditions
                            font.pixelSize: Theme.textSmall
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            maximumLineCount: 1
                        }
                    }
                    ColumnLayout {
                        spacing: 0
                        XLabel {
                            Layout.alignment: Qt.AlignRight
                            text: modelData.averageFps + " FPS"
                            color: Theme.fg
                            font.pixelSize: 18
                            font.weight: Font.DemiBold
                        }
                        XLabel {
                            Layout.alignment: Qt.AlignRight
                            text: "1% low " + modelData.onePercentLow + " · " + modelData.frames + " frames"
                            font.pixelSize: Theme.textSmall
                        }
                    }
                }
            }
        }
    }
    EmptyState {
        visible: view.runs.length === 0
        iconName: "chart-no-axes-combined"
        heading: "No captures yet"
        description: "Record the same scene with each graphics setting you want to compare, then import each run."
    }
    XCard {
        visible: view.runs.length >= 2
        Layout.fillWidth: true
        padding: 20
        XLabel {
            text: "Compare two runs"
            color: Theme.fg
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            ComboBox {
                id: baselineChoice
                model: view.runs
                textRole: "name"
                valueRole: "id"
                Layout.fillWidth: true
            }
            XIcon { name: "arrow-right"; size: 16 }
            ComboBox {
                id: candidateChoice
                model: view.runs
                textRole: "name"
                valueRole: "id"
                currentIndex: 1
                Layout.fillWidth: true
            }
            XButton {
                text: "Compare"
                primary: true
                onClicked: app.send("compareBenchmarks", {
                                        baseline: baselineChoice.currentValue,
                                        candidate: candidateChoice.currentValue
                                    })
            }
        }
        XLabel {
            visible: !!app.state.comparison
            text: app.state.comparison ? app.state.comparison.change + " average FPS. " + app.state.comparison.note : ""
            color: Theme.fg
            Layout.fillWidth: true
        }
    }
}
