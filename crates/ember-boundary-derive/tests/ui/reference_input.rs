use ember_boundary_derive::Boundary;

#[derive(Boundary)]
#[boundary(direction = "input")]
struct InputBorrow {
    label: &'static str,
}

fn main() {}
