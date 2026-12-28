import QtQuick

Canvas {
    antialiasing: true
    onPaint: {
        const c = getContext("2d");
        c.reset(); c.scale(width / 24, height / 24);
        c.strokeStyle = "#eeeeee"; c.lineWidth = 1.8; c.lineCap = "round";
        c.beginPath(); c.arc(12, 13, 7.5, -Math.PI / 3, Math.PI * 4 / 3); c.stroke();
        c.beginPath(); c.moveTo(12, 3); c.lineTo(12, 12); c.stroke();
    }
}
