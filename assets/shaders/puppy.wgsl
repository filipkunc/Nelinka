// One entry per evaluated Blender pose. Packed by animation::rig::palette.
struct Leg { ab: vec4f, cd: vec4f, axes: vec4f }
struct Pose { body: vec4f, ear: vec4f, legs: array<Leg,4> }
struct Palette { poses: array<Pose,34>, strips: array<vec4f,21> }
@group(2) @binding(0) var<uniform> rig: Palette;

fn unrotate(p: vec2f, axis: vec2f) -> vec2f {
    return vec2f(dot(p,axis),dot(p,vec2f(-axis.y,axis.x)));
}

// Body and ear are packed as premultiplied cutouts.
fn cutout(p: vec2f, row: f32) -> vec4f {
    let uv = (p + vec2f(0,row)) / vec2f(456,884);
    let color = textureSampleLevel(art,linear,uv,0.);
    return select(vec4f(0),color,all(p>=vec2f(0)) && all(p<vec2f(456,228)));
}
fn over(bg: vec4f, fg: vec4f) -> vec4f {
    return fg + bg * (1.-fg.a);
}

// Distance to the tapered limb between two joints.
fn segment(p: vec2f, a: vec2f, b: vec2f, r: f32, s: f32) -> f32 {
    let axis = b-a;
    let t = clamp(dot(p-a,axis)/dot(axis,axis),0.,1.);
    return distance(p,a+t*axis)-mix(r,s,t);
}
fn smoothJoin(a: f32, b: f32) -> f32 {
    let h = max(0.,1.-abs(a-b)/14.);
    return min(a,b)-3.5*h*h;
}
fn fur(front: bool, depth: f32, u: f32) -> vec3f {
    let start = select(0u,11u,front);
    let v = mix(rig.strips[start].x,416.,depth);
    var i = start+1u;
    for (; i<select(10u,20u,front); i++) {
        if rig.strips[i].x >= v { break; }
    }
    let a = rig.strips[i-1u];
    let b = rig.strips[i];
    let lr = mix(a.yz,b.yz,(v-a.x)/(b.x-a.x));
    let px = vec2i(round(vec2f(mix(lr.x,lr.y,u),v)));
    return textureLoad(art,px+vec2i(0,456),0).rgb;
}

fn limb(bg: vec4f, p: vec2f, leg: Leg, front: bool, farSide: bool) -> vec4f {
    let a = leg.ab.xy; let b = leg.ab.zw;
    let c = leg.cd.xy; let d = leg.cd.zw;
    let toe = leg.axes.xy;
    let r = select(vec2f(31,19),vec2f(22,16),front);
    let thigh = segment(p,a,b,r.x,r.y);
    let shin = segment(p,b,c,r.y,13.);
    let wrist = segment(p,c,d,13.,11.);
    let foot = segment(p,d,d+toe*13.,13.,11.);
    let dist = min(smoothJoin(smoothJoin(thigh,shin),wrist),foot);
    if dist > 2.5 { return bg; }
    let depth = max(0.,1.-(distance(p,d)+4.)/92.);
    let u = clamp(.5+dot(p-a,vec2f(leg.axes.w,-leg.axes.z))/74.,0.,1.);
    let hair = fur(front,depth,u)*select(1.,.84,farSide);
    let v = unrotate(p-d,toe);
    let dy = v.y-10.;
    let toeLine = v.y>=3. && v.y<14. && v.x>0. &&
        (abs(v.x-5.+dy*dy*.08)<1.2 || abs(v.x-14.+(dy+1.)*(dy+1.)*.07)<1.2);
    let ink = select(clamp(dist+2.5,0.,1.),1.,toeLine);
    let color = mix(hair,vec3f(26,12,6)/255.,ink);
    var alpha = clamp(2.5-dist,0.,1.);
    if !farSide && bg.a > .96 { alpha *= clamp((p.y-a.y+13.)/24.,0.,1.); }
    return over(bg,vec4f(color*alpha,alpha));
}

fn puppy(uv: vec2f, index: u32) -> vec4f {
    let pose = rig.poses[index];
    let point = uv * vec2f(456,228);
    let p = point-.5;
    let shoulder = vec2f(249,130);
    let body = shoulder + unrotate(point-shoulder-pose.body.xy,pose.body.zw);
    let pivot = vec2f(297,58);
    let ear = pivot + unrotate(body-pivot,pose.ear.xy);
    var color = limb(vec4f(0),p,pose.legs[2],false,true);
    color = limb(color,p,pose.legs[3],true,true);
    color = over(color,cutout(body,0.));
    color = over(color,cutout(ear,228.));
    color = limb(color,p,pose.legs[0],false,false);
    color = limb(color,p,pose.legs[1],true,false);
    return vec4f(color.rgb/max(color.a,.00001),color.a);
}
