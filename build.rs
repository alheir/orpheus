fn main() {
    embed_resource::compile("orpheus.rc", embed_resource::NONE).manifest_optional().unwrap();
}
