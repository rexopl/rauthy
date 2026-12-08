use crate::email::i18n::login_location::I18nEmailLoginLocation;
use crate::email::mailer::{EMail, EmailType};
use crate::email::mailer_callback::EMailCallback;
use crate::entity::theme::ThemeCssFull;
use crate::entity::users::User;
use crate::rauthy_config::RauthyConfig;
use askama::Template;
use std::time::Duration;
use tracing::error;

#[derive(Default, Template)]
#[template(path = "email/login_location.html")]
pub struct EMailLoginLocationHtml<'a> {
    pub lang: &'a str,
    pub theme_vars: String,
    pub email_sub_prefix: &'a str,
    pub ip: &'a str,
    pub user_agent: &'a str,
    pub location: &'a str,
    pub link_revoke: &'a str,
    pub link_account: &'a str,
    // i18n_email
    pub unknown_location: &'a str,
    pub if_invalid: &'a str,
    pub revoke_link: &'a str,
    pub account_link: &'a str,
}

#[derive(Default, Template)]
#[template(path = "email/login_location.txt")]
pub struct EmailLoginLocationTxt<'a> {
    pub email_sub_prefix: &'a str,
    pub ip: &'a str,
    pub user_agent: &'a str,
    pub location: &'a str,
    pub link_revoke: &'a str,
    pub link_account: &'a str,
    // i18n_email
    pub unknown_location: &'a str,
    pub if_invalid: &'a str,
    pub revoke_link: &'a str,
    pub account_link: &'a str,
}

pub async fn send_login_location(
    user: &User,
    ip: String,
    user_agent: String,
    location: Option<String>,
    revoke_code: String,
) {
    let pub_url = &RauthyConfig::get().pub_url_with_scheme;
    let link_revoke = format!(
        "{pub_url}/auth/v1/users/{}/revoke/{revoke_code}?ip={ip}",
        user.id
    );
    let link_account = format!("{pub_url}/auth/v1/account");
    let location = location.as_deref().unwrap_or_default();

    let i18n = I18nEmailLoginLocation::build(&user.language);
    let email_sub_prefix = &RauthyConfig::get().vars.email.sub_prefix;
    let text = EmailLoginLocationTxt {
        email_sub_prefix,
        ip: &ip,
        user_agent: &user_agent,
        location,
        link_revoke: &link_revoke,
        link_account: &link_account,
        unknown_location: i18n.unknown_location,
        if_invalid: i18n.if_invalid,
        revoke_link: i18n.revoke_link,
        account_link: i18n.account_link,
    };

    let theme_vars = ThemeCssFull::find_theme_variables_email()
        .await
        .unwrap_or_default();
    let html = EMailLoginLocationHtml {
        lang: user.language.as_str(),
        theme_vars,
        email_sub_prefix,
        ip: &ip,
        user_agent: &user_agent,
        location,
        link_revoke: &link_revoke,
        link_account: &link_account,
        unknown_location: i18n.unknown_location,
        if_invalid: i18n.if_invalid,
        revoke_link: i18n.revoke_link,
        account_link: i18n.account_link,
    };

    let req = EMail {
        typ: EmailType::LoginLocation,
        recipient_name: user.email_recipient_name(),
        address: user.email.to_string(),
        subject: format!("{email_sub_prefix} - {}", i18n.subject),
        text: Some(
            text.render()
                .expect("Template rendering: EMailLoginLocationTxt"),
        ),
        html: Some(
            html.render()
                .expect("Template rendering: EMailLoginLocationHtml"),
        ),
    };

    let res = RauthyConfig::get()
        .tx_email
        .send_timeout((req, EMailCallback::None), Duration::from_secs(10))
        .await;
    match res {
        Ok(_) => {}
        Err(ref e) => {
            error!(
                user.email, error = ?e,
                "sending login from new location email",
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_email_keeps_both_links_and_escapes_untrusted_data() {
        let mail = EMailLoginLocationHtml {
            lang: "pl",
            email_sub_prefix: "SantuOS ID",
            ip: "192.0.2.1",
            user_agent: "<script>alert(1)</script>",
            link_revoke: "https://id.example/revoke?x=1&y=2",
            link_account: "https://id.example/account",
            unknown_location: "Logowanie z nieznanej lokalizacji",
            if_invalid: "Cofnij dostęp, jeśli to nie Ty.",
            revoke_link: "Cofnij dostęp",
            account_link: "Panel konta",
            ..Default::default()
        };
        let html = mail.render().unwrap();
        assert!(html.contains("SantuOS ID"));
        assert!(html.contains("revoke?x=1"));
        assert!(html.contains("y=2"));
        assert!(html.contains("&amp;y=2") || html.contains("&#38;y=2"));
        assert!(html.contains("id.example") && html.contains("account"));
        assert!(!html.contains("<script>alert(1)</script>"));
    }
}
