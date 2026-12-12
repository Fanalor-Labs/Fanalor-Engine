(
    version: 2,
    entities: [
        (
            id: "019fe400-0000-7000-8000-0000000000b1",
            components: {
                "AudioListener": (active:true),
                "Camera3D": (projection:Perspective(fov_y_degrees:60.0,near:0.1),priority:0,active:true),
                "CameraFollow3D": (target:Some("019fe400-0000-7000-8000-0000000000b5"),mode:ThirdPerson(distance:4.0,arm_radius:0.2),offset:(0.0,0.6,0.0),pitch_limits:(-1.2,1.2),smoothing:10.0,look:Some((left:"look_left",right:"look_right",down:"look_down",up:"look_up")),look_speed:3.0),
                "Name": "Camera",
                "Transform3D": (translation:(0.0,2.545,3.864),rotation:(-0.130526,0.0,0.0,0.991445),scale:(1.0,1.0,1.0)),
            },
        ),
        (
            id: "019fe400-0000-7000-8000-0000000000b2",
            components: {
                "Environment3D": (ambient:(0.12,0.14,0.18),background:Gradient(top:(0.2,0.4,0.85),horizon:(0.62,0.76,0.92),bottom:(0.25,0.22,0.2))),
                "Name": "Sky",
            },
        ),
        (
            id: "019fe400-0000-7000-8000-0000000000b3",
            components: {
                "DirectionalLight3D": (color:(1.0,0.95,0.85),energy:2.5,shadows:Some(())),
                "Name": "Sun",
                "Transform3D": (translation:(0.0,8.0,0.0),rotation:(-0.446016,0.229575,0.11951,0.856787),scale:(1.0,1.0,1.0)),
            },
        ),
        (
            id: "019fe400-0000-7000-8000-0000000000b4",
            components: {
                "Collider3D": (shape:Box(half_extents:(0.5,0.5,0.5)),offset:(0.0,0.0,0.0)),
                "MeshInstance3D": (mesh:"builtin:cube",color:(0.4,0.5,0.38,1.0)),
                "Name": "Floor",
                "Transform3D": (translation:(0.0,-0.5,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(30.0,1.0,30.0)),
            },
        ),
        (
            id: "019fe400-0000-7000-8000-0000000000b5",
            components: {
                "CharacterBody3D": (up:(0.0,1.0,0.0),floor_max_angle:0.7853982,skin:0.01,snap:0.1,step_height:0.35,stop_on_slope:true,max_slides:6,push_force:30.0,constant_speed_on_slopes:false,carry_rotation:false),
                "Collider3D": (shape:Capsule(half_height:0.9,radius:0.3),offset:(0.0,0.0,0.0)),
                "Name": "Player",
                "Player": (speed:4.0,jump_speed:4.5),
                "Transform3D": (translation:(0.0,0.91,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)),
            },
        ),
        (
            id: "019fe400-0000-7000-8000-0000000000b6",
            components: {
                "MeshInstance3D": (mesh:"builtin:capsule",color:(0.35,0.75,1.0,1.0)),
                "Name": "Model",
                "Parent": "019fe400-0000-7000-8000-0000000000b5",
                "Transform3D": (translation:(0.0,0.0,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(0.6,0.9,0.6)),
            },
        ),
        (
            id: "019fe400-0000-7000-8000-0000000000b7",
            components: {
                "Collider3D": (shape:Box(half_extents:(0.5,0.5,0.5)),offset:(0.0,0.0,0.0)),
                "MeshInstance3D": (mesh:"builtin:cube",color:(0.75,0.5,0.3,1.0)),
                "Name": "Crate",
                "RigidBody3D": (body_type:Dynamic,mass:Total(5.0),velocity:(0.0,0.0,0.0),angular_velocity:(0.0,0.0,0.0),gravity_scale:1.0,linear_damping:0.0,angular_damping:0.0,lock_translation:(false,false,false),lock_rotation:(false,false,false),can_sleep:true),
                "Transform3D": (translation:(-2.5,0.5,-3.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)),
            },
        ),
        (
            id: "019fe400-0000-7000-8000-0000000000b8",
            components: {
                "Collider3D": (shape:Box(half_extents:(0.5,0.5,0.5)),offset:(0.0,0.0,0.0)),
                "MeshInstance3D": (mesh:"builtin:cube",color:(0.75,0.5,0.3,1.0)),
                "Name": "Crate 2",
                "RigidBody3D": (body_type:Dynamic,mass:Total(5.0),velocity:(0.0,0.0,0.0),angular_velocity:(0.0,0.0,0.0),gravity_scale:1.0,linear_damping:0.0,angular_damping:0.0,lock_translation:(false,false,false),lock_rotation:(false,false,false),can_sleep:true),
                "Transform3D": (translation:(-3.7,0.5,-3.3),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)),
            },
        ),
        (
            id: "019fe400-0000-7000-8000-0000000000b9",
            components: {
                "Collider3D": (shape:Box(half_extents:(0.5,0.5,0.5)),offset:(0.0,0.0,0.0)),
                "MeshInstance3D": (mesh:"builtin:cube",color:(0.75,0.5,0.3,1.0)),
                "Name": "Crate 3",
                "RigidBody3D": (body_type:Dynamic,mass:Total(5.0),velocity:(0.0,0.0,0.0),angular_velocity:(0.0,0.0,0.0),gravity_scale:1.0,linear_damping:0.0,angular_damping:0.0,lock_translation:(false,false,false),lock_rotation:(false,false,false),can_sleep:true),
                "Transform3D": (translation:(-3.1,1.5,-3.15),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)),
            },
        ),
    ],
)