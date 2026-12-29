//! Stable names and wire metadata for journal entries. Enemy serials survive wave changes.
use super::{view::round, *};
use star_engine::{Action, Cause, Change, Choice, Effect, Event, Fx, Motion, Note, Subject};
fn action(a: Action) -> (&'static str, &'static str) {
    match a {
        Action::Basic => ("basic", "普攻"),
        Action::Skill => ("skill", "战技"),
        Action::Ult => ("ult", "终结技"),
        Action::Wait => ("wait", "保留能量"),
        Action::Rival => ("field", "指定天敌"),
        Action::Follow => ("follow", "追加攻击"),
        Action::Extra => ("extra", "附加伤害"),
        Action::Thunder => ("thunder", "附加伤害"),
    }
}
pub(super) fn meta(f: Fx) -> (&'static str, &'static str) {
    use Fx::*;
    match f {
        Atk => ("atk", "攻击提升"),
        Boost => ("boost", "增伤"),
        Crit => ("crit", "暴伤"),
        Speed => ("speed", "加速"),
        Penetrate => ("penetrate", "穿透"),
        Efficiency => ("efficiency", "削韧效率"),
        SkillUp => ("skillup", "战技增伤"),
        Blessing => ("blessing", "赐福"),
        Rain => ("rain", "持续治疗"),
        Aura => ("aura", "全队攻击"),
        SwordAtk => ("swordAtk", "剑势攻击"),
        WindAtk => ("windAtk", "战术攻击"),
        AdvanceBuff => ("advanceBuff", "再部署"),
        FieldBuff => ("fieldBuff", "结界"),
        Resurge => ("resurge", "增幅"),
        Haste => ("haste", "自身加速"),
        SwordSpeed => ("swordSpeed", "剑势加速"),
        Weak => ("weak", "减防"),
        Slow => ("slow", "减速"),
        Dot => ("dot", "击破持续伤害"),
        Shock => ("shock", "触电"),
        Burn => ("burn", "灼烧"),
        FieldCd => ("fieldCd", "战技暴伤"),
        CardAtk => ("cardAtk", "光锥攻击"),
        CardCrit => ("cardCrit", "光锥暴击率"),
        CardCd => ("cardCd", "光锥暴伤"),
        CardSpeed => ("cardSpeed", "光锥速度"),
        CardDmg => ("cardDmg", "光锥增伤"),
        NextDmg => ("nextDmg", "接力增伤"),
        SetAtk => ("setAtk", "套装攻击"),
        SetCrit => ("setCrit", "套装暴击率"),
        SetCd => ("setCd", "套装暴伤"),
        SetSpeed => ("setSpeed", "套装加速"),
        SetBreak => ("setBreak", "套装击破特攻"),
        SetUlt => ("setUlt", "终结技增伤"),
        TraceCrit => ("traceCrit", "行迹暴击率"),
        TraceAtk => ("traceAtk", "行迹攻击"),
        TraceSpeed => ("traceSpeed", "行迹速度"),
        SoulAtk => ("soulAtk", "星魂攻击"),
        SoulSpeed => ("soulSpeed", "星魂加速"),
        SoulDmg => ("soulDmg", "星魂增伤"),
        Survive => ("survive", "求生反应"),
        Shielded => ("shielded", "减伤"),
        SoulBreak => ("soulBreak", "星魂击破特攻"),
        Ensnare => ("ensnare", "攻陷"),
        IceWeak => ("iceWeak", "冰抗降低"),
        Web => ("web", "游丝"),
        Ember => ("ember", "星火"),
        Spark => ("spark", "火花"),
        Plum => ("plum", "残梅绽"),
        SoulRain => ("soulRain", "星魂持续治疗"),
        Dream => ("dream", "梦游鱼"),
        Cipher => ("cipher", "谜诡"),
        Trick => ("trick", "叙述性诡计层数"),
        WardAtk => ("wardAtk", "遣神役鬼"),
        Song => ("song", "翎之咏叹调"),
        Befog => ("befog", "醇醉"),
        Barrier => ("barrier", "护盾"),
        Vulnerable => ("vulnerable", "易伤"),
        Frozen => ("frozen", "冻结"),
        Shear => ("shear", "风化"),
        Bleed => ("bleed", "裂伤"),
        Arcane => ("arcana", "奥迹"),
        Ash => ("ash", "烬煨"),
        Tide => ("tide", "持续伤害"),
        DotAmp => ("dotAmp", "持续伤害易伤"),
        Marked => ("marked", "反击标记"),
        BreakAmp => ("breakAmp", "击破易伤"),
        Exposed => ("exposed", "暴露"),
        Implanted => ("implanted", "植入弱点"),
        Focus => ("focus", "暴击率提高"),
        Inspire => ("inspire", "攻击力提高"),
        Momentum => ("momentum", "加速"),
        Grit => ("grit", "减伤"),
        Harmony => ("harmony", "暴伤提高"),
        Reprieve => ("reprieve", "生息"),
        Oath => ("oath", "追击易伤"),
        Vigil => ("vigil", "支援"),
        SuperBreak => ("superBreak", "伴舞"),
        Flash => ("flash", "削韧效率"),
        Fracture => ("fracture", "暴伤易伤"),
        Endurance => ("endurance", "抵御"),
        ChorusHit => ("chorusHit", "普攻附伤"),
        Synergy => ("synergy", "团队增伤"),
        Courage => ("courage", "鸣弦号令"),
        Burdened => ("burdened", "承负"),
        Mastery => ("mastery", "击破特攻"),
        DebtSpeed => ("debtSpeed", "收债人"),
        Fervor => ("fervor", "增伤"),
        Resonant => ("resonant", "共鸣增伤"),
        ShieldTaunt => ("shieldTaunt", "受击概率提高"),
        Rime => ("rime", "集真赤"),
        ThunderCore => ("thunderCore", "雷心"),
        RhythmAtk => ("rhythmAtk", "律动·攻击"),
        RhythmCd => ("rhythmCd", "律动·暴伤"),
        Mirage => ("mirage", "泡影"),
        FurnaceMark => ("furnaceMark", "炼狱"),
        NewVoice => ("newVoice", "新声"),
        Coffin => ("coffin", "棺的回响"),
        DreamStage => ("dreamStage", "戏梦"),
        ActorCd => ("actorCd", "伶人"),
        PearlMark => ("pearlMark", "献给明日的色彩"),
        GoodShow => ("goodShow", "好戏"),
        Mushroom => ("mushroom", "菇菇"),
        Lucky => ("lucky", "上上签"),
        Prizes => ("prizes", "爆点暴伤"),
        Rainfall => ("rainfall", "甘霖"),
        Ignition => ("ignition", "助燃"),
        Spotlight => ("spotlight", "王之娱乐"),
        SparkCrit => ("sparkCrit", "直播欢愉"),
        FlowerSeason => ("flowerSeason", "花季"),
        Melody => ("melody", "你我的旋律"),
        Pioneer => ("pioneer", "死水·双倍"),
        EffectResDown => ("effectResDown", "效果抵抗降低"),
        Midsummer => ("midsummer", "盛夏·暴伤"),
        JokeGate => ("jokeGate", "笑点四十·暴伤"),
        Ovation => ("ovation", "欢愉声援"),
        ResonantJoy => ("resonantJoy", "欢愉共鸣"),
        SummerIgnore => ("summerIgnore", "夏日·无视防御"),
        ReturnedAtk => ("returnedAtk", "神圣反刍·攻击"),
        FeastDef => ("feastDef", "暴食祭·防御降低"),
        SweepVuln => ("sweepVuln", "沉溺·受伤提高"),
    }
}
pub(super) fn effect(s: &State<'_>, e: &Effect) -> Value {
    use Fx::*;
    let (key, label) = meta(e.key);
    let trigger = match e.key {
        Rain | SoulRain => "ally_start",
        Dot | Shock | Burn | Web | Ember | Spark | Shear | Bleed | Arcane | Ash | Tide | Frozen => {
            "enemy_start"
        }
        _ => "stat",
    };
    let flat = trigger != "stat"
        || matches!(
            e.key,
            Atk | Blessing
                | Speed
                | Aura
                | SwordAtk
                | WindAtk
                | Haste
                | SwordSpeed
                | CardAtk
                | CardSpeed
                | SetAtk
                | SetSpeed
                | TraceAtk
                | WardAtk
                | Trick
                | TraceSpeed
                | SoulAtk
                | SoulSpeed
                | Survive
                | Barrier
                | Inspire
                | Momentum
                | Courage
                | DebtSpeed
                | Marked
                | Implanted
                | Reprieve
                | Rime
                | RhythmAtk
                | ReturnedAtk
                | Coffin
                | Mirage
                | Lucky
        );
    let cause = match e.cause {
        Cause::Action(a) => action(a).0,
        Cause::Talent => "talent",
        Cause::Card => "cone",
        Cause::Set => "set",
        Cause::Trace => "trace",
        Cause::Soul => "soul",
        Cause::Break => "break",
        Cause::Field => "field",
    };
    json!({"key":key,"label":label,"source":s.job.team[e.source].id,"cause":cause,"value":e.value,"unit":if flat{"flat"}else{"ratio"},"turns":e.turns,"trigger":trigger})
}
pub(super) fn changes(s: &State<'_>) -> Vec<Value> {
    use Change::*;
    s.changes
        .iter()
        .map(|c| {
            let mut v = effect(s, &c.effect);
            v["target"] = match c.target {
                Subject::Ally(i) => json!(s.job.team[i].id),
                Subject::Enemy(n) => json!(format!("e{n}")),
            };
            v["kind"] = match c.kind {
                Apply => "apply",
                Refresh => "refresh",
                Tick => "tick",
                Extend => "extend",
                Transfer => "transfer",
                Expire => "expire",
                Remove => "remove",
                Trigger => "trigger",
                Phase => "phase",
                Depart => "depart",
            }
            .into();
            if matches!(c.kind, Apply | Refresh | Tick | Extend) {
                v["previous"] = c.previous.into()
            }
            v
        })
        .collect()
}
pub(super) fn resources(s: &State<'_>) -> Vec<Value> {
    use Event::*;
    s.resources.iter().map(|r|{let u=&s.job.team[r.actor];let rule=u.resource.as_ref().unwrap();
 let event=match r.event{Skill=>"skill",Ult=>"ult",Targets=>"targets",Decay=>"decay",SwordProc=>"sword_proc",Breaks=>"breaks",Release=>"release",Follow=>"follow",SummonEnd=>"summon_end"};
 json!({"actor":u.id,"key":rule.key,"label":rule.label,"event":event,"before":r.before,"after":r.after,"cap":rule.cap,"overflow":r.overflow,"av":round(r.av,3)})}).collect()
}
impl Lab {
    fn name(&self, s: &State<'_>, i: usize) -> &str {
        &self.roster.0[&s.job.team[i].id].input.definition.name
    }
    pub(super) fn label(&self, s: &State<'_>, c: Choice, inspect: bool) -> String {
        if c.action == Action::Rival {
            return format!("指定天敌 · {}", self.name(s, c.actor));
        }
        if c.action == Action::Wait {
            return "留大 · 推进时间轴".into();
        }
        let target = if c.target == usize::MAX {
            "全体".into()
        } else if c.serial != 0 {
            format!(
                "{} {}{}",
                s.historical(c.serial).name,
                if inspect { 'E' } else { 'e' },
                c.serial
            )
        } else {
            self.name(s, c.target).to_owned()
        };
        format!(
            "{} · {} → {target}",
            self.name(s, c.actor),
            if c.boost == 0 {
                action(c.action).1
            } else {
                ["", "瞬华", "天矢阴", "盘拏耀跃"][c.boost as usize]
            }
        )
    }
    pub(super) fn note(&self, s: &State<'_>, n: &Note) -> Value {
        use Motion::*;
        let mut row = json!({"av":round(n.av,3),"wave":n.wave+1,"amount":round(n.amount,2),"step":n.step,"sp":n.sp});
        let name = |k| &s.historical(k).name;
        let id = |i: usize| &s.job.team[i].id;
        let (kind, text) = match &n.motion {
            Wave(count) => ("wave", format!("第 {} 波 · {count} 个目标", n.wave + 1)),
            Phase(k, p) => ("phase", format!("{} · 阶段 {p}", name(*k))),
            Link => ("link", "小怪退场 · 核心联动估算".into()),
            Strife(event) => {
                use star_engine::StrifeEvent as S;
                (
                    match event {
                        S::Erosion(_) | S::Wind(_) => "dot",
                        S::Regenerate => "heal",
                        _ => "field",
                    },
                    match *event {
                        S::Armor => "战甲破坏 · 首领失血".into(),
                        S::Exposed => "无甲受击 · 首领失血".into(),
                        S::Titan => "泰坦神躯破坏 · 全队回能".into(),
                        S::Glory => "不磨不灭的灾厄 · 荣耀".into(),
                        S::Conquer(count) => format!("受征伐者皆见灾殃 · 召唤 {count} 个征服物"),
                        S::Liberate(i) => format!("解除受征服 · {} · 首领失血", self.name(s, i)),
                        S::Absorb(count) => format!("吸收 {count} 个征服物 · 韧性保护"),
                        S::Lance => "天谴降 · 群体生命比例伤害".into(),
                        S::Plating(n) => format!("{} · 战甲破坏失血", name(n)),
                        S::Unguarded(n) => format!("{} · 无甲受击失血", name(n)),
                        S::Reinforce(n) => format!("召唤天谴斗士 ×{n}"),
                        S::Consume(n) => format!("吸收天谴斗士 ×{n}"),
                        S::Feast(i) => format!("生贽的饱食 · 吞噬 {}", self.name(s, i)),
                        S::Release(i) => format!("神圣反刍 · {} 获得攻击力", self.name(s, i)),
                        S::Rehearsal => "演出彩排".into(),
                        S::Interrupted => "阿哈时刻 · 打断彩排 · 笑点 +10".into(),
                        S::Dazzled(n) => format!("陶醉 · {} 失血", name(n)),
                        S::Archers(n) => format!("永夜颁示 · 召唤黑潮朽弓 ×{n}"),
                        S::ArcherLoss => "黑潮朽弓退场 · 黑日狮鹫失血".into(),
                        S::Eclipse => "日蚀预言 · 蓄力".into(),
                        S::Swarm(n) => format!("基因复制 · 召唤幼蛰虫 ×{n}"),
                        S::Rival(i) => format!("指定天敌 · {}", self.name(s, i)),
                        S::Erosion(i) => format!("热寂颂歌 · {} 侵蚀失血", self.name(s, i)),
                        S::Wind(i) => format!("振翅 · {} 风化", self.name(s, i)),
                        S::Split(n) => format!("幼蛰虫 e{n} · 次分裂"),
                        S::Explosion(n) => format!("蛰亡语 · e{n} 爆炸"),
                        S::Collapse => "虫群瓦解 · 陷入虚弱".into(),
                        S::Regenerate => "荒潮到临 · 首领恢复生命".into(),
                    },
                )
            }
            Recover(k) => ("recover", format!("{} · 恢复韧性", name(*k))),
            Dot(k, i, _) | Break(k, i) => {
                row["actor"] = json!(id(*i));
                row["targets"] = json!([format!("e{k}")]);
                if let Dot(_, _, f) = n.motion {
                    ("dot", format!("{} · {}", name(*k), meta(f).1))
                } else {
                    ("break", format!("{} · 击破", name(*k)))
                }
            }
            Enemy(k, i) => {
                row["actor"] = json!(format!("e{k}"));
                row["monster"] = s.historical(*k).id.into();
                row["name"] = json!(name(*k));
                row["targets"] = json!([id(*i)]);
                ("enemy", format!("{} → {}", name(*k), self.name(s, *i)))
            }
            Heal(i) => ("heal", format!("{} · 持续治疗", self.name(s, *i))),
            Field(count) => (
                "field",
                format!("记忆紊流 ×{count} · 每段设定 {}", s.job.turbulence),
            ),
            IceBreak => ("break", "阮•梅 · 冰属性击破伤害".into()),
            Plum => ("field", "残梅绽 · 延后恢复韧性".into()),
            Moon(x) => (
                "field",
                format!(
                    "镂月裁云之意 · {}",
                    ["攻击", "暴伤", "能量恢复"][*x as usize]
                ),
            ),
            Wait => ("wait", "留大 · 推进时间轴".into()),
            Player(c, targets) => {
                row["actor"] = json!(id(c.actor));
                row["targets"] = if c.target != usize::MAX {
                    json!([c.key(s.job)])
                } else {
                    json!(targets.iter().map(|&i| id(i)).collect::<Vec<_>>())
                };
                (action(c.action).0, self.label(s, *c, false))
            }
            Follow(i, count) => {
                row["actor"] = json!(id(*i));
                (
                    "follow",
                    if s.job.team[*i].kit == star_engine::Kit::Incense {
                        "灵砂 · 浮元".to_owned()
                    } else if *count == 0 {
                        format!("{} · 追加攻击", self.name(s, *i))
                    } else {
                        format!("景元 · 神君 {count} 段")
                    },
                )
            }
        };
        if matches!(n.motion, Player(..) | Follow(..)) {
            row["hits"] = Value::Object(
                n.hits
                    .iter()
                    .map(|(k, x)| (format!("e{k}"), json!(round(*x, 2))))
                    .collect(),
            )
        }
        row["kind"] = kind.into();
        row["text"] = text.into();
        row
    }
}
