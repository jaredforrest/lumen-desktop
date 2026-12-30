// Globals provided by Qt or the Electron main process at runtime.
declare const module: { exports: unknown };
declare const Locale: { ShortFormat: number; LongFormat: number };
declare const process: { env: Record<string, string> };
declare const console: { error(...args: unknown[]): void };
declare function require(name: string): any;
declare function setInterval(callback: () => void, delay: number): number;
declare function clearInterval(timer: number): void;
declare const Qt: Record<`Key_${string}` | "AltModifier" | "ControlModifier" | "ShiftModifier", number> & {
    callLater(callback: () => void): void;
};
interface QtLocale {
    dateFormat(format: number): string;
    timeFormat(format: number): string;
    standaloneDayName(index: number, format: number): string;
}
interface Date {
    toLocaleString(locale: QtLocale, pattern: string): string;
    toLocaleTimeString(locale: QtLocale, pattern: string): string;
}
