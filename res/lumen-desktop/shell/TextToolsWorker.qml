import QtQuick
import Quickshell.Io

Process {
    required property var tools
    required property var field
    required property var cancellation
    stdinEnabled: true
    command: ["lumen-text-tools"]
    onStarted: write(JSON.stringify(tools.request) + "\n")
    stdout: StdioCollector {
        onStreamFinished: {
            try {
                const data = JSON.parse(text);
                tools.error = data.error || data.message || "";
                tools.severity = data.error ? "error" : data.message ? "success" : "info";
                if (data.snippets)
                    tools.snippets = data.snippets;
                if (data.language)
                    tools.language = data.language;
                if (data.automaticReplacements !== undefined)
                    tools.automaticReplacements = data.automaticReplacements;
                if (data.recording !== undefined) {
                    tools.recording = data.recording;
                    if (tools.recording && !tools.visible) {
                        cancellation.running = true;
                        tools.recording = false;
                    }
                }
                if (tools.request.action === "dictation-finish" || tools.request.action === "dictation-cancel")
                    tools.recording = false;
                if (data.spelling) {
                    tools.spelling = data.spelling;
                    if (!data.spelling.length) {
                        tools.error = "No spelling errors found";
                        tools.severity = "success";
                    }
                }
                if (data.actions)
                    tools.detected = data.actions;
                if (data.text !== undefined)
                    field.text = data.text;
                if (data.definition !== undefined)
                    tools.definition = data.definition;
                if (data.error && !tools.visible)
                    tools.visible = true;
            } catch (e) {
                tools.error = "Text tools could not complete the request";
                tools.severity = "error";
            }
        }
    }
}
