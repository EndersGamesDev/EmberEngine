use ember_boundary_derive::Boundary;

#[derive(Boundary)]
#[boundary(direction = "output")]
struct NonStaticReference {
    label: &str,
}

fn main() {}
