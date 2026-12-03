//! Minimal specialized SPIR-V 1.3 emitter (Vulkan, Logical/GLSL450). Only the
//! instructions the two ColorPicker lowerings use. Float arithmetic is
//! decorated `NoContraction` so a multiply-add stays two roundings like the
//! original `v_mad_f32` / `v_madak_f32` / `v_mac_f32` operations.

pub(crate) fn op(dst: &mut Vec<u32>, opcode: u32, args: &[u32]) {
    dst.push(((1 + args.len() as u32) << 16) | opcode);
    dst.extend_from_slice(args);
}

pub(crate) fn string_words(s: &str) -> Vec<u32> {
    let mut bytes = s.as_bytes().to_vec();
    bytes.push(0);
    while bytes.len() % 4 != 0 {
        bytes.push(0);
    }
    bytes
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
        .collect()
}

pub(crate) struct Spv {
    caps: Vec<u32>,
    import: Vec<u32>,
    entry: Vec<u32>,
    modes: Vec<u32>,
    ann: Vec<u32>,
    decl: Vec<u32>,
    pub(crate) body: Vec<u32>,
    next: u32,
    pub(crate) glsl: u32,
}

pub(crate) const STORAGE_BUFFER: u32 = 12;
pub(crate) const UNIFORM_CONSTANT: u32 = 0;
pub(crate) const WORKGROUP: u32 = 4;
pub(crate) const PUSH_CONSTANT: u32 = 9;
pub(crate) const INPUT: u32 = 1;

impl Spv {
    pub(crate) fn new() -> Self {
        let mut s = Spv {
            caps: vec![],
            import: vec![],
            entry: vec![],
            modes: vec![],
            ann: vec![],
            decl: vec![],
            body: vec![],
            next: 1,
            glsl: 0,
        };
        op(&mut s.caps, 17, &[1]); // Shader
        s.glsl = s.id();
        let mut a = vec![s.glsl];
        a.extend(string_words("GLSL.std.450"));
        op(&mut s.import, 11, &a);
        s
    }
    pub(crate) fn id(&mut self) -> u32 {
        let n = self.next;
        self.next += 1;
        n
    }
    pub(crate) fn decl(&mut self, opcode: u32, args: &[u32]) -> u32 {
        let id = self.id();
        let mut a = vec![id];
        a.extend_from_slice(args);
        op(&mut self.decl, opcode, &a);
        id
    }
    pub(crate) fn variable(&mut self, ty: u32, class: u32) -> u32 {
        let id = self.id();
        op(&mut self.decl, 59, &[ty, id, class]);
        id
    }
    pub(crate) fn constant(&mut self, ty: u32, value: u32) -> u32 {
        let id = self.id();
        op(&mut self.decl, 43, &[ty, id, value]);
        id
    }
    pub(crate) fn decorate(&mut self, target: u32, decoration: &[u32]) {
        let mut a = vec![target];
        a.extend_from_slice(decoration);
        op(&mut self.ann, 71, &a);
    }
    pub(crate) fn member_decorate(&mut self, target: u32, member: u32, decoration: &[u32]) {
        let mut a = vec![target, member];
        a.extend_from_slice(decoration);
        op(&mut self.ann, 72, &a);
    }
    pub(crate) fn descriptor(&mut self, ty: u32, class: u32, binding: u32) -> u32 {
        let id = self.variable(ty, class);
        self.decorate(id, &[34, 0]); // DescriptorSet 0
        self.decorate(id, &[33, binding]);
        id
    }
    pub(crate) fn entry_point(&mut self, entry: u32, interface: &[u32], size: [u32; 3]) {
        let mut a = vec![5, entry]; // GLCompute
        a.extend(string_words("main"));
        a.extend_from_slice(interface);
        op(&mut self.entry, 15, &a);
        op(&mut self.modes, 16, &[entry, 17, size[0], size[1], size[2]]); // LocalSize
    }
    /// Value instruction in the function body.
    pub(crate) fn value(&mut self, opcode: u32, ty: u32, args: &[u32]) -> u32 {
        let id = self.id();
        let mut a = vec![ty, id];
        a.extend_from_slice(args);
        op(&mut self.body, opcode, &a);
        id
    }
    pub(crate) fn float_value(&mut self, opcode: u32, ty: u32, args: &[u32]) -> u32 {
        let id = self.value(opcode, ty, args);
        self.decorate(id, &[42]); // NoContraction
        id
    }
    pub(crate) fn glsl_ext(&mut self, ty: u32, inst: u32, args: &[u32]) -> u32 {
        let mut a = vec![self.glsl, inst];
        a.extend_from_slice(args);
        self.value(12, ty, &a)
    }
    pub(crate) fn branch_if(&mut self, condition: u32) -> u32 {
        let merge = self.id();
        let yes = self.id();
        op(&mut self.body, 247, &[merge, 0]);
        op(&mut self.body, 250, &[condition, yes, merge]);
        op(&mut self.body, 248, &[yes]);
        merge
    }
    pub(crate) fn end_if(&mut self, merge: u32) {
        op(&mut self.body, 249, &[merge]);
        op(&mut self.body, 248, &[merge]);
    }
    pub(crate) fn barrier(&mut self, scope_workgroup: u32, semantics: u32) {
        // OpControlBarrier Workgroup Workgroup AcquireRelease|WorkgroupMemory
        op(
            &mut self.body,
            224,
            &[scope_workgroup, scope_workgroup, semantics],
        );
    }
    pub(crate) fn finish(self) -> Vec<u32> {
        let mut out = vec![0x0723_0203, 0x0001_0300, 0, self.next, 0];
        out.extend(self.caps);
        out.extend(self.import);
        op(&mut out, 14, &[0, 1]); // Logical GLSL450
        out.extend(self.entry);
        out.extend(self.modes);
        out.extend(self.ann);
        out.extend(self.decl);
        out.extend(self.body);
        out
    }
}
