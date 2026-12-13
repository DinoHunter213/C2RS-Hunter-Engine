//! Scripts in a fake hunt: its creatures, the tick events, the hunt's
//! counters and rules, and values held in the game's range.

use super::*;

#[test]
fn creatures_in_a_hunt() {
    let s = Scratch::new("hunt");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            local spawned, killed = {}, {}
            on("spawn", function(e) spawned[#spawned + 1] = e.creature end)
            on("kill", function(e) killed[#killed + 1] = e end)
            on("hunt_start", function()
              print(game.inHunt(), world.spawn("c2:t-rex", 0, 0) ~= nil)
              local x, y, z = player.pos()
              local c = world.spawnNear("t-rex", 3000)
              print(c.valid, c.alive, c.species, c.name, c.index, spawned[#spawned] == c)
              print(math.floor(c.x - x + 0.5), math.floor(c.z - z + 0.5), c.yaw, world.count())
              c.data.mine = true
              print(c:kill(), c.alive, #killed, killed[1].creature == c, c:kill(), c.data.mine)
              c.health = 0
              print(#killed, world.count(), world.count({all = true}), world.nearest({dead = true}) == c)
              print(pcall(function() c.target = c end))
              keep = c
            end)
            on("new_hunt", function()
              print("stale", keep and keep.valid, pcall(function() return keep.x end))
              print(world.spawn("c2:t-rex", 0, 0))
            end)
            "#,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 7);
    rt.hunt_start(&mut game);
    rt.new_hunt(&mut game, 8);
    let t = texts(&rt.take_lines());
    assert!(t[0].starts_with("stale nil false"), "{t:?}");
    assert_eq!(t[1], "nil");
    assert_eq!(t[2], "true true");
    assert_eq!(t[3], "true true c2:t-rex T-Rex 1 true");
    assert_eq!(t[4], "3000 0 270.0 2");
    assert_eq!(t[5], "true false 1 true false true");
    assert_eq!(t[6], "1 1 2 true");
    assert!(
        t[7].starts_with("false") && t[7].contains("itself"),
        "{t:?}"
    );
    assert!(t[8].starts_with("stale false false"), "{t:?}");
    assert!(t[8].contains("creature #2 no longer exists"), "{t:?}");
}

#[test]
fn tick_events_change_what_happens_and_cancel_it() {
    let s = Scratch::new("tick");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            on("hit", function(e)
              print("hit", e.creature.species, e.weapon, e.damage, e.mortal)
              e.damage = e.damage * 2
              e.cancelled = e.weapon == 1
            end)
            on("trophy", function(e) e.points = 99; e.cancelled = true end)
            on("player_death", function(e) print("death", e.cause, e.killer); e.cancelled = true end)
            on("noise", function(e) e.radius = "far" end)
            "#,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    let id = game.spawn(1, 0.0, 0.0, 0.0).unwrap();
    let mut hit = TickEvent::Hit {
        creature: id,
        weapon: 0,
        damage: 4.0,
        mortal: false,
    };
    assert!(!rt.hook(&mut game, &mut hit));
    assert!(matches!(hit, TickEvent::Hit { damage, .. } if damage == 8.0));
    let mut hit = TickEvent::Hit {
        creature: id,
        weapon: 1,
        damage: 4.0,
        mortal: false,
    };
    assert!(rt.hook(&mut game, &mut hit), "cancelled");
    // `trophy` cannot be cancelled; its points are written back.
    let mut trophy = TickEvent::Trophy {
        creature: id,
        points: 10,
    };
    assert!(!rt.hook(&mut game, &mut trophy));
    assert_eq!(
        trophy,
        TickEvent::Trophy {
            creature: id,
            points: 99
        }
    );
    assert!(rt.hook(&mut game, &mut TickEvent::PlayerDeath { killer: None }));
    // Not a number: the radius stays.
    let mut noise = TickEvent::Noise {
        pos: [0.0; 3],
        radius: 500.0,
    };
    assert!(!rt.hook(&mut game, &mut noise));
    assert!(matches!(noise, TickEvent::Noise { radius, .. } if radius == 500.0));
    // Nobody listens: nothing runs.
    let mut call = TickEvent::Call {
        species: "c2:t-rex".into(),
    };
    assert!(!rt.hook(&mut game, &mut call));
    let t = texts(&rt.take_lines());
    assert_eq!(t[0], "hit c2:t-rex 0 4.0 false");
    assert_eq!(t[2], "death environment nil");
}

#[test]
fn huge_values_stay_in_the_games_range() {
    let s = Scratch::new("huge-values");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            on("hunt_start", function()
              player.maxHealth(1e7)
              local sp = world.species("c2:moshops")
              sp.health = 1e10
              sp.scaleMin = 1e7
              sp.scaleRange = 1e7
              sp.killCamera = {height = 1e300, distance = -5}
              print(pcall(function() sp.killCamera = {waterHeight = 0/0} end))
              print(pcall(function() sp.killCamera = {distance = -math.huge} end))
              print(pcall(hunt.balance, "SCORE_BONUS_NO_RADAR", 0/0))
              print(pcall(hunt.balance, "SCORE_BONUS_NO_RADAR", math.huge))
            end)
            "#,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    assert_eq!(
        game.edits,
        [
            "maxHealth 1000000",
            "0 Health(1000000.0)",
            "0 ScaleMin(100.0)",
            "0 ScaleRange(100.0)",
            "0 KillCamera(Some(KillCamera { height: 20000.0, distance: 0.0, water_height: 20000.0, \
             water_distance: 0.0, water_depth: 0.0 }))"
        ]
    );
    let t = texts(&rt.take_lines());
    assert_eq!(t.len(), 4, "{t:?}");
    for line in &t {
        assert!(
            line.starts_with("false") && line.contains("finite"),
            "{t:?}"
        );
    }
    assert_eq!(game.rules, None, "no balance was set");
}

#[test]
fn hunt_counters_rules_and_balance() {
    let s = Scratch::new("hunt-api");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            print(hunt.credits(), hunt.rules.relocateDelay)
            hunt.rules.scoreMultiplier = 3
            on("hunt_start", function()
              print(hunt.credits(), hunt.credits(5), hunt.credits())
              local r = hunt.rules
              print(r.relocateDelay, r.resupplyInWater, math.type(r.flyerCredits), r.scoreMultiplier)
              r.relocateDelay = 30
              print(r.relocateDelay, tostring(r))
              print(hunt.balance("SCORE_BONUS_CAMOUFLAGE", 7), r.bonusCamouflage,
                hunt.balance("SCORE_BONUS_CAMOUFLAGE", nil), hunt.balance("NO_SUCH_KEY"))
              print(pcall(function() r.noSuchRule = 1 end))
              print(player.addCredits(10), player.credits())
            end)
            "#,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::default();
    rt.start(&mut game);
    game.in_hunt = true;
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    let t = texts(&rt.take_lines());
    assert_eq!(t[0], "nil 60.0");
    assert_eq!(t[1], "0 5 5");
    assert_eq!(t[2], "60.0 false integer 3.0");
    assert_eq!(t[3], "30.0 HuntRules");
    assert_eq!(t[4], "7.0 7.0 0.0 nil");
    assert!(
        t[5].starts_with("false") && t[5].contains("no rule noSuchRule"),
        "{t:?}"
    );
    assert_eq!(t[6], "10 10");
}
