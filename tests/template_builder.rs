use rs_mailkit::{
    EmailTemplateDto, EmailTemplateFactory, RendererOptions, SimpleMessageParams,
    build_html_template, build_html_template_with, build_plain_text_template,
};

fn simple_dto() -> EmailTemplateDto {
    EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
        subject: "Welcome".to_string(),
        header: "Hello".to_string(),
        body: "This is a message.".to_string(),
        ..Default::default()
    })
}

#[test]
fn builds_an_upload_ready_html_template() {
    let html = build_html_template(&simple_dto());
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("This is a message."));
    assert!(html.contains("Hello"));
}

#[test]
fn builds_an_upload_ready_plain_text_template() {
    let text = build_plain_text_template(&simple_dto());
    assert!(text.contains("This is a message."));
}

#[test]
fn passes_styling_options_through_to_the_html_builder() {
    let html = build_html_template_with(
        &simple_dto(),
        &RendererOptions {
            max_width: Some("720px".to_string()),
            ..Default::default()
        },
    );
    assert!(html.contains("max-width:720px"));
}

#[test]
fn uses_the_primary_color_for_action_buttons() {
    let dto = EmailTemplateDto {
        action_url: Some("https://example.com".to_string()),
        action_text: Some("Go".to_string()),
        ..simple_dto()
    };
    let html = build_html_template_with(
        &dto,
        &RendererOptions {
            primary_color: Some("#123456".to_string()),
            ..Default::default()
        },
    );
    assert!(html.contains("#123456"));
}
