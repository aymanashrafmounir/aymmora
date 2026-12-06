use crate::albumaty::selector;
use crate::problem;
use scraper::Html;
use serde::Deserialize;
use serde_json::json;
use worker::{
    Env, Fetch, Headers, Method, Request, RequestInit, Response, Result, Url, console_error,
};

const FORM_ORIGIN: &str = "https://docs.google.com";
const CONFIRMATION: &str = "Aymmora demo request recorded.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DemoRequest {
    email: String,
    #[serde(default)]
    name: String,
}

pub(crate) async fn send(
    submission: DemoRequest,
    env: &Env,
    headers: &Headers,
) -> Result<Response> {
    let email = submission.email.trim();
    let name = submission.name.trim();
    if !valid_email(email)
        || name.chars().count() > 80
        || submission.name.chars().any(char::is_control)
    {
        return problem(400, "Enter a valid email and a name of up to 80 characters");
    }

    let ip = headers
        .get("CF-Connecting-IP")?
        .unwrap_or_else(|| "local".into());
    if !env
        .rate_limiter("DEMO_REQUEST_LIMIT")?
        .limit(ip)
        .await?
        .success
    {
        let mut response = problem(429, "Too many demo requests. Try again in a minute")?;
        response.headers_mut().set("Retry-After", "60")?;
        return Ok(response);
    }

    let form_id = env.var("DEMO_FORM_ID")?.to_string();
    let email_field = env.var("DEMO_FORM_EMAIL_FIELD")?.to_string();
    let name_field = env.var("DEMO_FORM_NAME_FIELD")?.to_string();
    if form_id.is_empty()
        || !form_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        || !valid_field(&email_field)
        || !valid_field(&name_field)
    {
        return problem(503, "Demo requests are temporarily unavailable");
    }

    let mut form = Url::parse(FORM_ORIGIN)?;
    form.query_pairs_mut()
        .append_pair(&email_field, email)
        .append_pair(&name_field, name);
    let url = format!("{FORM_ORIGIN}/forms/d/e/{form_id}/formResponse?hl=en");
    let request_headers = Headers::new();
    request_headers.set("Content-Type", "application/x-www-form-urlencoded")?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(request_headers)
        .with_body(Some(form.query().unwrap_or_default().into()));
    let mut response = Fetch::Request(Request::new_with_init(&url, &init)?)
        .send()
        .await?;
    if response.status_code() != 200 || !confirmed(&response.text().await?) {
        console_error!(
            "Demo request provider did not confirm receipt (status {})",
            response.status_code()
        );
        return problem(502, "Could not send your demo request. Please try again.");
    }
    Ok(Response::from_json(&json!({ "accepted": true }))?.with_status(201))
}

fn valid_field(field: &str) -> bool {
    field
        .strip_prefix("entry.")
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
}

fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    email.len() <= 254
        && (1..=64).contains(&local.len())
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&byte))
        && domain.contains('.')
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

fn confirmed(html: &str) -> bool {
    Html::parse_document(html)
        .select(&selector("div, p"))
        .any(|element| element.text().collect::<String>().trim() == CONFIRMATION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_email_addresses() {
        assert!(valid_email("listener+demo@example.com"));
        for bad in [
            "missing-domain",
            "listener@example",
            "a@@example.com",
            "a..b@example.com",
            "a@-example.com",
        ] {
            assert!(!valid_email(bad));
        }
    }

    #[test]
    fn rejects_form_pages_that_only_embed_the_confirmation_as_settings() {
        assert!(confirmed("<div>Aymmora demo request recorded.</div>"));
        assert!(!confirmed(
            r#"<script>const message = "Aymmora demo request recorded.";</script>"#
        ));
        assert!(!confirmed("<form>Please sign in</form>"));
    }
}
