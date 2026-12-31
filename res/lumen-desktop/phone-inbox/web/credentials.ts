async function pair(payload: unknown) {
  const r = await fetch("/pair", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  if (!r.ok) throw Error("Desktop pairing is unavailable or was declined. Check the desktop setup window.");
  return r.json();
}
async function confirmPhone(response: PublicKeyCredential) {
  const registration = response.toJSON();
  const options = await pair({ registration });
  const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(options.publicKey);
  if (
    publicKey.challenge.byteLength !== 40 ||
    publicKey.userVerification !== "required" ||
    publicKey.rpId !== location.hostname
  )
    throw Error("Unexpected pairing request");
  const digest = await crypto.subtle.digest(
    "SHA-256",
    (response.response as AuthenticatorAttestationResponse).attestationObject,
  );
  const fingerprint = Array.from(new Uint8Array(digest).slice(0, 12), (b) => b.toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase()
    .match(/.{4}/g)!
    .join(" ");
  cards.replaceChildren();
  notice.textContent = "Confirm the new passkey, then compare all six groups on the desktop.";
  element(cards, "pre", fingerprint);
  const proof = await new Promise<Credential | null>((resolve, reject) => {
    const verify = element(cards, "button", "Verify new passkey");
    const timer = setTimeout(() => {
      verify.remove();
      reject(Error("Pairing expired. Restart desktop setup."));
    }, 120000);
    verify.onclick = () => {
      clearTimeout(timer);
      verify.remove();
      navigator.credentials.get({ publicKey }).then(resolve, reject);
    };
  });
  notice.textContent = "Compare all six groups. Confirm on the desktop only if they match.";
  const result = await pair({ assertion: (proof as PublicKeyCredential).toJSON() });
  if (!result.ok) throw Error("Pairing was cancelled.");
}
async function sign(id: string, action: "approve" | "deny" | "enroll", reviewed?: RequestOptions) {
  const create = action === "enroll",
    api = window.PublicKeyCredential;
  const parse = create ? api?.parseCreationOptionsFromJSON : api?.parseRequestOptionsFromJSON;
  if (!parse) throw Error("Open in an updated Safari with passkey support.");
  const options = action === "approve" ? reviewed : await call(id, action);
  if (action === "approve" && !options) throw Error("Review the request again.");
  const publicKey = create
    ? api.parseCreationOptionsFromJSON(options.publicKey)
    : api.parseRequestOptionsFromJSON(options.publicKey);
  if (action === "deny" && publicKey.challenge.byteLength !== 32) throw Error("Invalid denial challenge.");
  const response = (
    create
      ? await navigator.credentials.create({ publicKey: publicKey as PublicKeyCredentialCreationOptions })
      : await navigator.credentials.get({ publicKey })
  ) as PublicKeyCredential;
  if (create) await confirmPhone(response);
  await call(id, action, response.toJSON());
  if (create) await pair({ finish: true });
  opened = "";
  await refresh(true);
}
