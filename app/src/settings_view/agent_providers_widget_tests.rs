use super::*;

#[test]
fn long_model_lists_start_collapsed_and_short_ones_expanded() {
    assert_eq!(
        visible_model_range("short", MODELS_PAGE_SIZE),
        0..MODELS_PAGE_SIZE
    );
    assert_eq!(visible_model_range("long", MODELS_PAGE_SIZE + 1), 0..0);

    set_models_collapsed("long", false);
    assert_eq!(
        visible_model_range("long", MODELS_PAGE_SIZE + 1),
        0..MODELS_PAGE_SIZE
    );
}

#[test]
fn page_is_clamped_when_the_list_shrinks() {
    set_models_collapsed("p", false);
    set_models_page("p", 3);
    assert_eq!(visible_model_range("p", 65), 60..65);
    assert_eq!(visible_model_range("p", 45), 40..45);
    assert_eq!(visible_model_range("p", 40), 20..40);
}

#[test]
fn reveal_model_expands_and_jumps_to_its_page() {
    reveal_model("p", 65);
    assert_eq!(visible_model_range("p", 66), 60..66);
}
