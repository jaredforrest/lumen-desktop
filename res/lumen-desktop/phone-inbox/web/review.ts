type Review = { context: string; prefix: string };
type RequestOptions = { publicKey: PublicKeyCredentialRequestOptionsJSON };
type Display = {
  title: string;
  detail: string;
  argv?: string[];
  rows?: [string, string][];
  digest?: string;
  files?: [string, number][];
};
// Only the exact bytes used for rendering can produce an approval challenge.
async function reviewedRequest(review: Review, options: RequestOptions): Promise<Display> {
  if (!review || typeof review.context !== "string" || !/^[0-9a-f]{80}$/.test(review.prefix)) fail();
  const encoder = new TextEncoder();
  const bytes = new Uint8Array([
    ...encoder.encode("Lumen approve v1\0"),
    ...review.prefix.match(/../g)!.map((v) => parseInt(v, 16)),
    ...encoder.encode(review.context),
  ]);
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  const expected = btoa(String.fromCharCode(76, 85, 77, 49, ...hash))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replace(/=+$/, "");
  if (
    options?.publicKey?.challenge !== expected ||
    options.publicKey.userVerification !== "required" ||
    options.publicKey.rpId !== location.hostname
  )
    fail();
  const c = JSON.parse(review.context);
  if (c.host !== "jalio-desk") fail();
  return describe(c);
}
function fail(): never {
  throw Error("Request details do not match. Approval blocked.");
}
type Native = Record<string, unknown> & { service: string; operation: string };
type Context = {
  uid: number;
  pid: number;
  account: string;
  native: Native;
  method: string;
  target: number;
  argv: unknown;
  unit: string;
  request: Display;
};
function describe(c: Context): Display {
  if (Object.hasOwn(c, "native")) return nativePrompt(c);
  if (Array.isArray(c.argv)) {
    if (
      c.uid !== 1000 ||
      c.target !== 0 ||
      !c.argv.length ||
      !c.argv.every((a: unknown) => typeof a === "string" && /^[ -~]+$/.test(a))
    )
      fail();
    return { title: "Administrator request", detail: c.method + " · jalio → root", argv: c.argv };
  }
  if (c.unit === "archive-cleanup.service" && Array.isArray(c.request?.files))
    return { ...c.request, title: "Delete archived files" };
  if (c.unit === "phone-rehearsal.service") return { title: "Test approval", detail: c.request.detail };
  return fail();
}
function checkSudo(n: Native) {
  if (
    n.requester !== "jalio" ||
    n.authenticateAs !== "jalio" ||
    !["Run", "Edit", "Validate", "List", "Check"].includes(n.operation) ||
    !Array.isArray(n.argv) ||
    !n.argv.every((a: unknown) => typeof a === "string") ||
    (n.operation === "Run" && (!n.argv.length || !n.resolvedCommand || !n.targetUser))
  )
    fail();
}
function checkPolicy(n: Native) {
  if (
    n.subjectUid !== 1000 ||
    !n.action ||
    typeof n.action !== "string" ||
    !n.subject ||
    !n.caller ||
    !n.initiator ||
    !n.details ||
    typeof n.details !== "object"
  )
    fail();
}
function nativePrompt(c: Context): Display {
  const n = c.native;
  if (
    !n ||
    c.uid !== 1000 ||
    c.account !== "jalio" ||
    !Number.isSafeInteger(c.pid) ||
    c.pid <= 0 ||
    Object.hasOwn(c, "argv") ||
    Object.hasOwn(c, "unit")
  )
    fail();
  // ASCII JSON escapes keep control characters, bidi marks and argument boundaries visible.
  const exact = (v: unknown) =>
    JSON.stringify(v, null, 2).replace(
      /[^\x20-\x7e\n]/g,
      (ch) => "\\u" + ch.charCodeAt(0).toString(16).padStart(4, "0"),
    );
  const row = (label: string, value: unknown): [string, string] => [label, exact(value)];
  const rows = [];
  let title;
  if (n.service === "sudo") {
    checkSudo(n);
    title = "sudo · " + n.operation;
    rows.push(
      row("Target account", n.targetUser),
      row("Command", n.resolvedCommand),
      row("Arguments including argv[0]", n.argv),
    );
  } else if (n.service === "polkit-1") {
    checkPolicy(n);
    title = "Polkit request";
    rows.push(row("Policy action", n.action), row("Requesting process", n.subject));
    if (n.argv) rows.push(row("Arguments including argv[0]", n.argv));
  } else return fail();
  const rest = { ...n };
  for (const key of n.service === "sudo"
    ? ["targetUser", "resolvedCommand", "argv"]
    : ["action", "subject", "argv"])
    delete rest[key];
  rows.push(row("Additional request data", rest));
  return { title, detail: "Authenticate as jalio · Process " + c.pid, rows };
}
