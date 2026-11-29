use ember_boundary_derive::Boundary;

#[derive(Boundary)]
#[boundary(direction = "both")]
struct BidirectionalBorrow {
    label: &'static str,
}

fn main() {}
