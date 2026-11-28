use crate::app_state::{
    BranchSnapshot, LeafSnapshot, PaneFlex, SplitDirection, TerminalPaneSnapshot,
};
use crate::tab::SelectedTabColor;

use super::*;

fn leaf(is_focused: bool, contents: LeafContents) -> PaneNodeSnapshot {
    PaneNodeSnapshot::Leaf(LeafSnapshot {
        is_focused,
        custom_vertical_tabs_title: None,
        contents,
    })
}

fn terminal(cwd: &str) -> LeafContents {
    LeafContents::Terminal(TerminalPaneSnapshot {
        uuid: Vec::new(),
        cwd: Some(cwd.to_owned()),
        shell_launch_data: None,
        is_active: false,
        is_read_only: false,
        input_config: None,
        llm_model_override: None,
        active_profile_id: None,
        conversation_ids_to_restore: Vec::new(),
        active_conversation_id: None,
    })
}

fn branch(children: Vec<PaneNodeSnapshot>) -> PaneNodeSnapshot {
    PaneNodeSnapshot::Branch(BranchSnapshot {
        direction: SplitDirection::Horizontal,
        children: children.into_iter().map(|c| (PaneFlex(1.0), c)).collect(),
    })
}

#[test]
fn a_tab_flattens_its_pane_tree_to_leaves_in_layout_order() {
    let tab = TabSnapshot {
        custom_title: Some("work".to_owned()),
        root: branch(vec![
            leaf(false, terminal("/a")),
            branch(vec![
                leaf(true, terminal("/b")),
                leaf(false, LeafContents::Welcome {
                    startup_directory: None,
                }),
            ]),
        ]),
        default_directory_color: None,
        selected_color: SelectedTabColor::default(),
        left_panel: None,
        right_panel: None,
    };

    let pane = |kind: &str, focused: bool, cwd: Option<&str>| PaneStatus {
        kind: kind.to_owned(),
        focused,
        cwd: cwd.map(str::to_owned),
    };
    assert_eq!(
        tab_status(&tab),
        TabStatus {
            title: Some("work".to_owned()),
            panes: vec![
                pane("terminal", false, Some("/a")),
                pane("terminal", true, Some("/b")),
                pane("welcome", false, None),
            ],
        }
    );
}
