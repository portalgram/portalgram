use super::model::Item;
use crate::ui::metrics as st;
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
pub fn gifs(items: &[Item], width: f32) -> (Vec<Cell>, f32) {
    let mut cells = Vec::new();
    let mut top = 0.;
    let mut row = Vec::<(usize, i32)>::new();
    let mut sum = 0;
    let big = (st::SELECTOR_WIDTH - st::SELECTOR_GIF_LEFT) as i32;
    for (i, item) in items.iter().enumerate() {
        if !row.is_empty() && (row.len() >= 5 || sum >= big) {
            top += finish(&row, sum, width, top, &mut cells);
            row.clear();
            sum = 0;
        }
        let w = ((item.width.max(1) as u64 * st::SELECTOR_GIF_HEIGHT as u64
            / item.height.max(1) as u64) as i32)
            .max(st::SELECTOR_GIF_MIN as i32);
        if !row.is_empty() {
            sum += st::SELECTOR_GIF_SKIP as i32;
        }
        sum += w;
        row.push((i, w));
    }
    if !row.is_empty() {
        top += finish(
            &row,
            if row.len() >= 5 || sum >= big { sum } else { 0 },
            width,
            top,
            &mut cells,
        );
    }
    (cells, top)
}
fn finish(
    row: &[(usize, i32)],
    mut desired: i32,
    width: f32,
    top: f32,
    cells: &mut Vec<Cell>,
) -> f32 {
    let mut order = (0..row.len()).collect::<Vec<_>>();
    order.sort_by_key(|i| row[*i].1);
    let mut available = (width - st::SELECTOR_GIF_LEFT) as i32;
    let mut widths = vec![0; row.len()];
    for index in order {
        let w = if desired > 0 {
            row[index].1 * available / desired
        } else {
            row[index].1
        };
        let w = w.max(st::SELECTOR_GIF_MIN as i32);
        widths[index] = w;
        if desired > 0 {
            available -= w;
            desired -= row[index].1;
            if index > 0 {
                available -= st::SELECTOR_GIF_SKIP as i32;
                desired -= st::SELECTOR_GIF_SKIP as i32;
            }
        }
    }
    let mut x = st::SELECTOR_GIF_LEFT;
    let mut height = 0_f32;
    for (index, &(item, _)) in row.iter().enumerate() {
        let w = widths[index] as f32;
        let h = st::SELECTOR_GIF_HEIGHT;
        cells.push(Cell {
            index: item,
            x,
            y: top,
            width: w,
            height: h,
        });
        height = height.max(h);
        x += w + st::SELECTOR_GIF_SKIP;
    }
    height + st::SELECTOR_GIF_SKIP
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mosaic_preserves_saved_order_and_spacing() {
        let items = (0..8)
            .map(|id| Item {
                id,
                kind: 3,
                width: 160,
                height: 90,
                locked: false,
                emoji: String::new(),
            })
            .collect::<Vec<_>>();
        let (cells, height) = gifs(&items, 345.);
        assert_eq!(
            cells.iter().map(|c| c.index).collect::<Vec<_>>(),
            (0..8).collect::<Vec<_>>()
        );
        assert!(height > 0.);
        assert!(cells.iter().all(|c| c.height == st::SELECTOR_GIF_HEIGHT));
        assert!(
            (cells[2].y - cells[0].y - st::SELECTOR_GIF_HEIGHT - st::SELECTOR_GIF_SKIP).abs() < 0.1
        );
        assert_eq!(cells[0].x, 11.);
        assert!((cells[1].x - cells[0].x - cells[0].width - 3.).abs() < 0.1);
    }
}
