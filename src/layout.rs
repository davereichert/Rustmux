#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDirection {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutNode {
    Pane(usize),
    Split {
        direction: SplitDirection,
        ratio: u16,
        left: Box<LayoutNode>,
        right: Box<LayoutNode>,
    },
}

#[derive(Debug, Clone, Copy)]
struct BoundingBox {
    id: usize,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl BoundingBox {
    fn center_x(&self) -> f64 {
        self.x + self.w / 2.0
    }

    fn center_y(&self) -> f64 {
        self.y + self.h / 2.0
    }
}

impl LayoutNode {
    /// Replaces the target pane leaf with a split containing the target pane (left/top)
    /// and new pane (right/bottom), with default ratio 50.
    pub fn split_pane(self, target_id: usize, new_id: usize, direction: SplitDirection) -> Self {
        match self {
            LayoutNode::Pane(id) => {
                if id == target_id {
                    LayoutNode::Split {
                        direction,
                        ratio: 50,
                        left: Box::new(LayoutNode::Pane(target_id)),
                        right: Box::new(LayoutNode::Pane(new_id)),
                    }
                } else {
                    LayoutNode::Pane(id)
                }
            }
            LayoutNode::Split {
                direction: split_dir,
                ratio,
                left,
                right,
            } => LayoutNode::Split {
                direction: split_dir,
                ratio,
                left: Box::new(left.split_pane(target_id, new_id, direction)),
                right: Box::new(right.split_pane(target_id, new_id, direction)),
            },
        }
    }

    /// Checks if a pane ID exists in this subtree.
    pub fn contains(&self, id: usize) -> bool {
        match self {
            LayoutNode::Pane(pane_id) => *pane_id == id,
            LayoutNode::Split { left, right, .. } => left.contains(id) || right.contains(id),
        }
    }

    /// Removes `target_id`. If `target_id` is a leaf child of a split, the remaining
    /// sibling collapses up to replace the parent split. If removing the root leaf, returns `None`.
    pub fn remove_pane(self, target_id: usize) -> Option<Self> {
        match self {
            LayoutNode::Pane(id) => {
                if id == target_id {
                    None
                } else {
                    Some(LayoutNode::Pane(id))
                }
            }
            LayoutNode::Split {
                direction,
                ratio,
                left,
                right,
            } => {
                if left.contains(target_id) {
                    match left.remove_pane(target_id) {
                        Some(new_left) => Some(LayoutNode::Split {
                            direction,
                            ratio,
                            left: Box::new(new_left),
                            right,
                        }),
                        None => Some(*right),
                    }
                } else if right.contains(target_id) {
                    match right.remove_pane(target_id) {
                        Some(new_right) => Some(LayoutNode::Split {
                            direction,
                            ratio,
                            left,
                            right: Box::new(new_right),
                        }),
                        None => Some(*left),
                    }
                } else {
                    Some(LayoutNode::Split {
                        direction,
                        ratio,
                        left,
                        right,
                    })
                }
            }
        }
    }

    /// Returns all leaf pane IDs in in-order depth-first traversal.
    pub fn pane_ids(&self) -> Vec<usize> {
        let mut ids = Vec::new();
        self.collect_pane_ids(&mut ids);
        ids
    }

    fn collect_pane_ids(&self, out: &mut Vec<usize>) {
        match self {
            LayoutNode::Pane(id) => out.push(*id),
            LayoutNode::Split { left, right, .. } => {
                left.collect_pane_ids(out);
                right.collect_pane_ids(out);
            }
        }
    }

    /// Returns the next pane ID in traversal order, wrapping around.
    pub fn cycle_next(&self, current_id: usize) -> usize {
        let ids = self.pane_ids();
        if ids.is_empty() {
            return current_id;
        }
        match ids.iter().position(|&id| id == current_id) {
            Some(idx) => ids[(idx + 1) % ids.len()],
            None => ids[0],
        }
    }

    /// Returns the previous pane ID in traversal order, wrapping around.
    pub fn cycle_prev(&self, current_id: usize) -> usize {
        let ids = self.pane_ids();
        if ids.is_empty() {
            return current_id;
        }
        match ids.iter().position(|&id| id == current_id) {
            Some(idx) => ids[(idx + ids.len() - 1) % ids.len()],
            None => ids[0],
        }
    }

    /// Determines which pane should receive focus when navigating in the given direction.
    pub fn find_adjacent(&self, current_id: usize, direction: NavDirection) -> Option<usize> {
        let mut boxes = Vec::new();
        self.collect_boxes(0.0, 0.0, 1000.0, 1000.0, &mut boxes);

        let current = boxes.iter().find(|b| b.id == current_id)?;

        const EPS: f64 = 1e-4;

        struct Candidate {
            id: usize,
            primary_dist: f64,
            overlap: f64,
            secondary_dist: f64,
        }

        let mut candidates = Vec::new();

        for b in &boxes {
            if b.id == current_id {
                continue;
            }

            match direction {
                NavDirection::Left => {
                    let primary_dist = current.x - (b.x + b.w);
                    if primary_dist < -EPS || b.center_x() >= current.center_x() + EPS {
                        continue;
                    }
                    let overlap = (current.y + current.h).min(b.y + b.h) - current.y.max(b.y);
                    let secondary_dist = (current.center_y() - b.center_y()).abs();
                    candidates.push(Candidate {
                        id: b.id,
                        primary_dist: primary_dist.max(0.0),
                        overlap,
                        secondary_dist,
                    });
                }
                NavDirection::Right => {
                    let primary_dist = b.x - (current.x + current.w);
                    if primary_dist < -EPS || b.center_x() <= current.center_x() - EPS {
                        continue;
                    }
                    let overlap = (current.y + current.h).min(b.y + b.h) - current.y.max(b.y);
                    let secondary_dist = (current.center_y() - b.center_y()).abs();
                    candidates.push(Candidate {
                        id: b.id,
                        primary_dist: primary_dist.max(0.0),
                        overlap,
                        secondary_dist,
                    });
                }
                NavDirection::Up => {
                    let primary_dist = current.y - (b.y + b.h);
                    if primary_dist < -EPS || b.center_y() >= current.center_y() + EPS {
                        continue;
                    }
                    let overlap = (current.x + current.w).min(b.x + b.w) - current.x.max(b.x);
                    let secondary_dist = (current.center_x() - b.center_x()).abs();
                    candidates.push(Candidate {
                        id: b.id,
                        primary_dist: primary_dist.max(0.0),
                        overlap,
                        secondary_dist,
                    });
                }
                NavDirection::Down => {
                    let primary_dist = b.y - (current.y + current.h);
                    if primary_dist < -EPS || b.center_y() <= current.center_y() - EPS {
                        continue;
                    }
                    let overlap = (current.x + current.w).min(b.x + b.w) - current.x.max(b.x);
                    let secondary_dist = (current.center_x() - b.center_x()).abs();
                    candidates.push(Candidate {
                        id: b.id,
                        primary_dist: primary_dist.max(0.0),
                        overlap,
                        secondary_dist,
                    });
                }
            }
        }

        if candidates.is_empty() {
            return None;
        }

        // Find the minimum primary distance among all candidates
        let min_primary_dist = candidates
            .iter()
            .map(|c| c.primary_dist)
            .fold(f64::INFINITY, f64::min);

        // Keep candidates that are closest along the primary axis
        let mut nearest: Vec<&Candidate> = candidates
            .iter()
            .filter(|c| c.primary_dist <= min_primary_dist + 1e-2)
            .collect();

        // Sort by:
        // 1. Positive overlap preferred over non-positive
        // 2. Larger overlap
        // 3. Smaller secondary distance (center-to-center distance)
        // 4. Tie-breaker by ID
        nearest.sort_by(|a, b| {
            let a_has_overlap = a.overlap > 0.0;
            let b_has_overlap = b.overlap > 0.0;

            if a_has_overlap != b_has_overlap {
                return b_has_overlap.cmp(&a_has_overlap);
            }

            if a_has_overlap && (a.overlap - b.overlap).abs() > 1e-3 {
                return b
                    .overlap
                    .partial_cmp(&a.overlap)
                    .unwrap_or(std::cmp::Ordering::Equal);
            }

            if (a.secondary_dist - b.secondary_dist).abs() > 1e-3 {
                return a
                    .secondary_dist
                    .partial_cmp(&b.secondary_dist)
                    .unwrap_or(std::cmp::Ordering::Equal);
            }

            a.id.cmp(&b.id)
        });

        nearest.first().map(|c| c.id)
    }

    fn collect_boxes(&self, x: f64, y: f64, w: f64, h: f64, boxes: &mut Vec<BoundingBox>) {
        match self {
            LayoutNode::Pane(id) => {
                boxes.push(BoundingBox {
                    id: *id,
                    x,
                    y,
                    w,
                    h,
                });
            }
            LayoutNode::Split {
                direction,
                ratio,
                left,
                right,
            } => {
                let r = ((*ratio).clamp(1, 99) as f64) / 100.0;
                match direction {
                    SplitDirection::Vertical => {
                        let left_w = w * r;
                        let right_w = w - left_w;
                        left.collect_boxes(x, y, left_w, h, boxes);
                        right.collect_boxes(x + left_w, y, right_w, h, boxes);
                    }
                    SplitDirection::Horizontal => {
                        let top_h = h * r;
                        let bottom_h = h - top_h;
                        left.collect_boxes(x, y, w, top_h, boxes);
                        right.collect_boxes(x, y + top_h, w, bottom_h, boxes);
                    }
                }
            }
        }
    }
}
