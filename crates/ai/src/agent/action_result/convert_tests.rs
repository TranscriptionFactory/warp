use super::*;

#[test]
fn mcp_success_preserves_structured_records_alongside_content() {
    let structured_content = serde_json::json!({"runs": [{"id": "example-run-1"}]});
    let result = rmcp::model::CallToolResult {
        content: vec![rmcp::model::Content::text("Found one run.")],
        structured_content: Some(structured_content.clone()),
        is_error: None,
        meta: None,
    };

    let api::call_mcp_tool_result::Result::Success(success) = convert_mcp_tool_call_result(result)
    else {
        panic!("expected successful MCP tool result");
    };

    assert_eq!(success.results.len(), 2);
    assert!(matches!(
        &success.results[0].result,
        Some(api::call_mcp_tool_result::success::result::Result::Text(text))
            if text.text == "Found one run."
    ));
    assert!(matches!(
        &success.results[1].result,
        Some(api::call_mcp_tool_result::success::result::Result::Text(text))
            if serde_json::from_str::<serde_json::Value>(&text.text).unwrap() == structured_content
    ));
}

#[test]
fn ask_user_question_skipped_by_auto_approve_converts_to_skipped_answers() {
    let result = api::request::input::tool_call_result::Result::from(
        AskUserQuestionResult::SkippedByAutoApprove {
            question_ids: vec!["q1".to_string(), "q2".to_string()],
        },
    );

    let api::request::input::tool_call_result::Result::AskUserQuestion(result) = result else {
        panic!("expected ask_user_question result");
    };

    let Some(api::ask_user_question_result::Result::Success(success)) = result.result else {
        panic!("expected success result");
    };

    assert_eq!(success.answers.len(), 2);
    assert_eq!(success.answers[0].question_id, "q1");
    assert_eq!(success.answers[1].question_id, "q2");
    assert!(matches!(
        success.answers[0].answer,
        Some(AskUserQuestionAnswer::Skipped(()))
    ));
    assert!(matches!(
        success.answers[1].answer,
        Some(AskUserQuestionAnswer::Skipped(()))
    ));
}
