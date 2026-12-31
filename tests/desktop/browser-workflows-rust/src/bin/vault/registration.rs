use super::*;

fn evaluate(browser: &mut PipeTransport, session: &str, expression: &str) -> Result<Value> {
    let value = browser.request(
        "Runtime.evaluate",
        json!({"expression":expression,"returnByValue":true}),
        Some(session),
        Duration::from_secs(5),
    )?;
    if !value["exceptionDetails"].is_null() {
        return Err(fail("Disposable web form script rejected"));
    }
    Ok(value["result"]["value"].clone())
}
fn selector(browser: &mut PipeTransport, session: &str, css: &str) -> Result<()> {
    let expression = format!("!!document.querySelector({})", serde_json::to_string(css)?);
    wait("Expected registration field", 15, || {
        Ok(evaluate(browser, session, &expression)?
            .as_bool()
            .filter(|value| *value))
    })?;
    Ok(())
}
fn fill(browser: &mut PipeTransport, session: &str, css: &str, value: &str) -> Result<()> {
    selector(browser, session, css)?;
    evaluate(
        browser,
        session,
        &format!(
            "document.querySelector({}).focus()",
            serde_json::to_string(css)?
        ),
    )?;
    for character in value.chars() {
        browser.request("Input.dispatchKeyEvent", json!({"type":"char","text":character.to_string(),
                    "unmodifiedText":character.to_string()}), Some(session), Duration::from_secs(5))?;
    }
    for typ in ["keyDown", "keyUp"] {
        browser.request(
            "Input.dispatchKeyEvent",
            json!({"type":typ,"key":"Tab","code":"Tab","windowsVirtualKeyCode":9}),
            Some(session),
            Duration::from_secs(5),
        )?;
    }
    Ok(())
}
fn percent(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
pub(super) fn open(
    o: &Options,
    environment: &BTreeMap<String, String>,
    browser_slot: &mut Option<PipeTransport>,
) -> Result<String> {
    let profile = Path::new("/home/fixture/browser");
    fs::create_dir(profile)?;
    let command = vec![
        o.browser.display().to_string(),
        format!("--user-data-dir={}", profile.display()),
        "--headless".into(),
        "--disable-gpu".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--remote-debugging-pipe".into(),
        "about:blank".into(),
    ];
    *browser_slot = Some(PipeTransport::start(
        &command,
        environment,
        &o.output.join("browser.log"),
    )?);
    let browser = browser_slot.as_mut().ok_or("Browser process missing")?;
    browser.request(
        "Browser.getVersion",
        json!({}),
        None,
        Duration::from_secs(15),
    )?;
    let targets = browser.request("Target.getTargets", json!({}), None, Duration::from_secs(5))?;
    let target = targets["targetInfos"]
        .as_array()
        .ok_or("Browser targets missing")?
        .iter()
        .find(|row| row["type"] == "page")
        .ok_or("Browser page missing")?;
    let session = browser.request(
        "Target.attachToTarget",
        json!({"targetId":target["targetId"],"flatten":true}),
        None,
        Duration::from_secs(5),
    )?["sessionId"]
        .as_str()
        .ok_or("Browser session missing")?
        .to_owned();
    Ok(session)
}
pub(super) fn register(
    browser: &mut PipeTransport,
    session: &str,
    email: &str,
    token: &str,
    password: &str,
) -> Result<()> {
    for method in ["Page.enable", "Network.enable", "Runtime.enable"] {
        browser.request(method, json!({}), Some(session), Duration::from_secs(5))?;
    }
    let url = signup_url(email, token);
    browser.request(
        "Page.navigate",
        json!({"url":url}),
        Some(session),
        Duration::from_secs(10),
    )?;
    fill(
        browser,
        session,
        "input#input-password-form_new-password",
        password,
    )?;
    fill(
        browser,
        session,
        "input#input-password-form_new-password-confirm",
        password,
    )?;
    evaluate(
        browser,
        session,
        "(()=>{const \
            e=document.querySelector('input[formcontrolname=checkForBreaches]');if(e&&e.checked)e.click();return \
            true})()",
    )?;
    submit_registration(browser, session)
}

fn submit_registration(browser: &mut PipeTransport, session: &str) -> Result<()> {
    let button = "Array.from(document.querySelectorAll('button,a')).find(e=>e.textContent.trim()==='Create account')";
    wait("Create account button", 15, || {
        Ok(evaluate(browser, session, &format!("!!({button})"))?
            .as_bool()
            .filter(|value| *value))
    })?;
    evaluate(
        browser,
        session,
        &format!(
            "(()=>{{const b=({button});if(b.disabled||!b.form)throw Error('Registration \
                unavailable');b.form.requestSubmit(b);return true}})()"
        ),
    )?;
    wait("Web registration completion", 15, || {
        Ok(evaluate(
            browser,
            session,
            "!document.querySelector('input#input-password-form_new-password')",
        )?
        .as_bool()
        .filter(|value| *value))
    })?;
    Ok(())
}

fn signup_url(email: &str, token: &str) -> String {
    format!(
        "{ORIGIN}/#/finish-signup?email={}&token={}",
        percent(email),
        percent(token)
    )
}

#[test]
fn signup_preserves_distinct_encoded_parameters() {
    assert_eq!(
        signup_url("a+b@example.invalid", "x&y=z"),
        "https://127.0.0.1:8237/#/finish-signup?email=a%2Bb%40example.invalid&token=x%26y%3Dz"
    );
}
