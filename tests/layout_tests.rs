#[path = "../src/layout.rs"]
mod layout;

use layout::{LayoutNode, NavDirection, SplitDirection};

#[test]
fn test_single_pane_root() {
    let node = LayoutNode::Pane(1);
    assert_eq!(node.pane_ids(), vec![1]);
}

#[test]
fn test_split_pane_vertical() {
    let root = LayoutNode::Pane(1);
    let split = root.split_pane(1, 2, SplitDirection::Vertical);

    assert_eq!(
        split,
        LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 50,
            left: Box::new(LayoutNode::Pane(1)),
            right: Box::new(LayoutNode::Pane(2)),
        }
    );
    assert_eq!(split.pane_ids(), vec![1, 2]);
}

#[test]
fn test_split_pane_horizontal() {
    let root = LayoutNode::Pane(1);
    let split = root.split_pane(1, 2, SplitDirection::Horizontal);

    assert_eq!(
        split,
        LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 50,
            left: Box::new(LayoutNode::Pane(1)),
            right: Box::new(LayoutNode::Pane(2)),
        }
    );
    assert_eq!(split.pane_ids(), vec![1, 2]);
}

#[test]
fn test_split_nested_panes() {
    // Split pane 1 vertically with 2, then split pane 2 horizontally with 3
    let tree = LayoutNode::Pane(1)
        .split_pane(1, 2, SplitDirection::Vertical)
        .split_pane(2, 3, SplitDirection::Horizontal);

    assert_eq!(tree.pane_ids(), vec![1, 2, 3]);

    match tree {
        LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 50,
            left,
            right,
        } => {
            assert_eq!(*left, LayoutNode::Pane(1));
            match *right {
                LayoutNode::Split {
                    direction: SplitDirection::Horizontal,
                    ratio: 50,
                    left: inner_left,
                    right: inner_right,
                } => {
                    assert_eq!(*inner_left, LayoutNode::Pane(2));
                    assert_eq!(*inner_right, LayoutNode::Pane(3));
                }
                _ => panic!("Expected horizontal split on the right"),
            }
        }
        _ => panic!("Expected vertical split at root"),
    }
}

#[test]
fn test_split_nonexistent_pane_is_noop() {
    let root = LayoutNode::Pane(1);
    let unchanged = root.split_pane(99, 2, SplitDirection::Vertical);
    assert_eq!(unchanged, LayoutNode::Pane(1));
}

#[test]
fn test_remove_root_leaf_returns_none() {
    let root = LayoutNode::Pane(1);
    assert_eq!(root.remove_pane(1), None);
}

#[test]
fn test_remove_pane_from_split_collapses_sibling() {
    // Vertical split of 1 and 2
    let tree = LayoutNode::Pane(1).split_pane(1, 2, SplitDirection::Vertical);

    // Remove left child (1) -> should collapse to right child (2)
    let after_removing_1 = tree.clone().remove_pane(1);
    assert_eq!(after_removing_1, Some(LayoutNode::Pane(2)));

    // Remove right child (2) -> should collapse to left child (1)
    let after_removing_2 = tree.remove_pane(2);
    assert_eq!(after_removing_2, Some(LayoutNode::Pane(1)));
}

#[test]
fn test_remove_pane_nested_collapse() {
    // Tree: SplitV(Pane(1), SplitH(Pane(2), Pane(3)))
    let tree = LayoutNode::Pane(1)
        .split_pane(1, 2, SplitDirection::Vertical)
        .split_pane(2, 3, SplitDirection::Horizontal);

    // Removing 2 should collapse the right branch to Pane(3)
    let after_removing_2 = tree.clone().remove_pane(2);
    assert_eq!(
        after_removing_2,
        Some(LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 50,
            left: Box::new(LayoutNode::Pane(1)),
            right: Box::new(LayoutNode::Pane(3)),
        })
    );

    // Removing 1 should collapse the root split to SplitH(Pane(2), Pane(3))
    let after_removing_1 = tree.remove_pane(1);
    assert_eq!(
        after_removing_1,
        Some(LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 50,
            left: Box::new(LayoutNode::Pane(2)),
            right: Box::new(LayoutNode::Pane(3)),
        })
    );
}

#[test]
fn test_remove_nonexistent_pane_is_noop() {
    let tree = LayoutNode::Pane(1).split_pane(1, 2, SplitDirection::Vertical);
    let unchanged = tree.clone().remove_pane(99);
    assert_eq!(unchanged, Some(tree));
}

#[test]
fn test_cycle_navigation() {
    let tree = LayoutNode::Pane(1)
        .split_pane(1, 2, SplitDirection::Vertical)
        .split_pane(2, 3, SplitDirection::Horizontal);

    assert_eq!(tree.cycle_next(1), 2);
    assert_eq!(tree.cycle_next(2), 3);
    assert_eq!(tree.cycle_next(3), 1);

    assert_eq!(tree.cycle_prev(1), 3);
    assert_eq!(tree.cycle_prev(2), 1);
    assert_eq!(tree.cycle_prev(3), 2);

    // Unknown pane id defaults safely to first pane
    assert_eq!(tree.cycle_next(99), 1);
    assert_eq!(tree.cycle_prev(99), 1);

    // Single pane cycles to itself
    let single = LayoutNode::Pane(1);
    assert_eq!(single.cycle_next(1), 1);
    assert_eq!(single.cycle_prev(1), 1);
}

#[test]
fn test_find_adjacent_single_pane() {
    let single = LayoutNode::Pane(1);
    assert_eq!(single.find_adjacent(1, NavDirection::Left), None);
    assert_eq!(single.find_adjacent(1, NavDirection::Right), None);
    assert_eq!(single.find_adjacent(1, NavDirection::Up), None);
    assert_eq!(single.find_adjacent(1, NavDirection::Down), None);
    assert_eq!(single.find_adjacent(99, NavDirection::Right), None);
}

#[test]
fn test_find_adjacent_vertical_split() {
    // [Pane 1 | Pane 2]
    let tree = LayoutNode::Pane(1).split_pane(1, 2, SplitDirection::Vertical);

    assert_eq!(tree.find_adjacent(1, NavDirection::Right), Some(2));
    assert_eq!(tree.find_adjacent(1, NavDirection::Left), None);
    assert_eq!(tree.find_adjacent(1, NavDirection::Up), None);
    assert_eq!(tree.find_adjacent(1, NavDirection::Down), None);

    assert_eq!(tree.find_adjacent(2, NavDirection::Left), Some(1));
    assert_eq!(tree.find_adjacent(2, NavDirection::Right), None);
    assert_eq!(tree.find_adjacent(2, NavDirection::Up), None);
    assert_eq!(tree.find_adjacent(2, NavDirection::Down), None);
}

#[test]
fn test_find_adjacent_horizontal_split() {
    // [ Pane 1 ]
    // ----------
    // [ Pane 2 ]
    let tree = LayoutNode::Pane(1).split_pane(1, 2, SplitDirection::Horizontal);

    assert_eq!(tree.find_adjacent(1, NavDirection::Down), Some(2));
    assert_eq!(tree.find_adjacent(1, NavDirection::Up), None);
    assert_eq!(tree.find_adjacent(1, NavDirection::Left), None);
    assert_eq!(tree.find_adjacent(1, NavDirection::Right), None);

    assert_eq!(tree.find_adjacent(2, NavDirection::Up), Some(1));
    assert_eq!(tree.find_adjacent(2, NavDirection::Down), None);
    assert_eq!(tree.find_adjacent(2, NavDirection::Left), None);
    assert_eq!(tree.find_adjacent(2, NavDirection::Right), None);
}

#[test]
fn test_find_adjacent_grid_layout() {
    // 2x2 grid:
    // [ 1 | 3 ]
    // [ 2 | 4 ]
    // Root: Vertical split -> Left: SplitH(1, 2), Right: SplitH(3, 4)
    let tree = LayoutNode::Pane(1)
        .split_pane(1, 3, SplitDirection::Vertical)
        .split_pane(1, 2, SplitDirection::Horizontal)
        .split_pane(3, 4, SplitDirection::Horizontal);

    assert_eq!(tree.pane_ids(), vec![1, 2, 3, 4]);

    // From pane 1 (top-left)
    assert_eq!(tree.find_adjacent(1, NavDirection::Right), Some(3));
    assert_eq!(tree.find_adjacent(1, NavDirection::Down), Some(2));
    assert_eq!(tree.find_adjacent(1, NavDirection::Left), None);
    assert_eq!(tree.find_adjacent(1, NavDirection::Up), None);

    // From pane 2 (bottom-left)
    assert_eq!(tree.find_adjacent(2, NavDirection::Right), Some(4));
    assert_eq!(tree.find_adjacent(2, NavDirection::Up), Some(1));
    assert_eq!(tree.find_adjacent(2, NavDirection::Left), None);
    assert_eq!(tree.find_adjacent(2, NavDirection::Down), None);

    // From pane 3 (top-right)
    assert_eq!(tree.find_adjacent(3, NavDirection::Left), Some(1));
    assert_eq!(tree.find_adjacent(3, NavDirection::Down), Some(4));
    assert_eq!(tree.find_adjacent(3, NavDirection::Right), None);
    assert_eq!(tree.find_adjacent(3, NavDirection::Up), None);

    // From pane 4 (bottom-right)
    assert_eq!(tree.find_adjacent(4, NavDirection::Left), Some(2));
    assert_eq!(tree.find_adjacent(4, NavDirection::Up), Some(3));
    assert_eq!(tree.find_adjacent(4, NavDirection::Right), None);
    assert_eq!(tree.find_adjacent(4, NavDirection::Down), None);
}

#[test]
fn test_find_adjacent_t_split() {
    // [   | 2 ]
    // [ 1 |---]
    // [   | 3 ]
    // Pane 1 is left full-height, 2 is top-right, 3 is bottom-right
    let tree = LayoutNode::Pane(1)
        .split_pane(1, 2, SplitDirection::Vertical)
        .split_pane(2, 3, SplitDirection::Horizontal);

    assert_eq!(tree.find_adjacent(2, NavDirection::Left), Some(1));
    assert_eq!(tree.find_adjacent(3, NavDirection::Left), Some(1));
    assert_eq!(tree.find_adjacent(2, NavDirection::Down), Some(3));
    assert_eq!(tree.find_adjacent(3, NavDirection::Up), Some(2));

    // Navigating right from pane 1 should land on pane 2 or 3
    let right_from_1 = tree.find_adjacent(1, NavDirection::Right);
    assert!(
        right_from_1 == Some(2) || right_from_1 == Some(3),
        "Expected Some(2) or Some(3), got {right_from_1:?}"
    );
}
