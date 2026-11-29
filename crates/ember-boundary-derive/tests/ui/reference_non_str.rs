use ember_boundary_derive::Boundary;

#[derive(Boundary)]
#[boundary(direction = "output")]
struct NonStringReference {
    value: &'static u8,
}

fn main() {}
