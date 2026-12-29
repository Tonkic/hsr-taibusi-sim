//! Base-tree bindings. TeamLab profiles/rotation and Nous character templates
//! supply action semantics; all scalable coefficients come from the local tree.
use super::*;
use star_engine::{Rule, Rule::*, Shape, Shape::*};
pub(super) struct Binding {
    pub id: &'static str,
    pub role: &'static str,
    pub rule: Rule,
    pub skill: Shape,
    pub ult: Shape,
    pub lens: [usize; 6],
    pub extra: &'static [(u32, usize)],
    pub scope: &'static str,
}
const D: &str = "输出";
const S: &str = "辅助";
const H: &str = "治疗";
const G: &str = "群攻";
macro_rules! bind {
    ($id:literal,$role:ident,$rule:ident,$s:ident,$u:ident,[$a:literal,$b:literal,$c:literal],$scope:literal $(,$key:literal:$n:literal)*)=>{
        Binding{id:stringify!($id),role:$role,rule:$rule,skill:$s,ult:$u,lens:[$a,$b,$c,0,0,0],extra:&[$(($key,$n)),*],scope:$scope}
    }
}
#[rustfmt::skip]
pub(super) const RULES:[Binding;81]=[
 bind!(1001,S,IceShield,Ally,All,[5,4,2],"单盾、反击、冻结"),
 bind!(1004,S,Gravity,Bounce,All,[4,4,1],"弹射减速、禁锢推条"),
 bind!(1005,D,Detonate,Blast,All,[3,5,3],"触电、引爆、普攻追击"),
 bind!(1006,S,Implant,Enemy,Enemy,[7,4,5],"弱点植入与降防"),
 bind!(1008,D,BloodPrice,Enemy,Blast,[2,2,1],"耗血与损血增伤"),
 bind!(1014,D,Resonance,Blast,All,[4,3,8],"共鸣回能、弹射、强化普攻",101408:4),
 bind!(1015,D,Circuit,Enemy,Enemy,[5,3,1],"连续战技、充能追击"),
 bind!(1104,S,Fortress,Enemy,Team,[4,3,1],"冻结、群盾、复起"),
 bind!(1107,D,Retaliate,All,Team,[2,5,3],"标记与强化反击"),
 bind!(1108,D,WindShear,Bounce,All,[2,4,4],"风化叠层、持续易伤"),
 bind!(1111,D,Fist,Enemy,Enemy,[5,5,2],"裂伤、斗志强化普攻",111108:2),
 bind!(1112,D,Account,Enemy,Team,[2,4,3],"负债证明与账账时钟"),
 bind!(1201,D,Tiles,Team,All,[3,1,1],"抽牌和强化普攻",120108:2),
 bind!(1203,H,Abyss,Ally,All,[4,2,4],"急救、白花结界"),
 bind!(1205,D,Hellscape,Team,Blast,[4,7,4],"地狱变、损血与追击",120508:5),
 bind!(1207,S,Bow,Team,Enemy,[2,3,3],"鸣弦、双暴"),
 bind!(1208,S,Matrix,Team,All,[5,1,3],"分摊、反转、减伤"),
 bind!(1209,D,Soulsteel,Enemy,Enemy,[1,3,6],"智剑连心、追击"),
 bind!(1210,S,Firekiss,Blast,All,[5,2,6],"灼烧引爆、吞火"),
 bind!(1211,H,Invigorate,Ally,Team,[4,3,5],"弹射治疗、生息、复活"),
 bind!(1212,D,Syzygy,Enemy,Blast,[2,4,7],"朔望、转魄与强化战技",121209:3),
 bind!(1214,D,Karma,Blast,Enemy,[2,3,3],"无视弱点削韧、恶报追击"),
 bind!(1215,S,Burden,Enemy,Ally,[2,3,2],"承负回点、加速"),
 bind!(1218,S,Ashen,Blast,All,[3,5,6],"烬煨、易伤"),
 bind!(1220,D,Aureus,Enemy,Enemy,[1,4,6],"飞黄、追击、六段斩击",122008:2),
 bind!(1221,D,Parry,Blast,Team,[4,8,3],"招架、反击与回血"),
 bind!(1223,D,Prey,Enemy,Enemy,[2,1,3],"猎物、计次追击"),
 bind!(1224,D,Master,Other,Enemy,[3,3,3],"拜师、充能强化普攻",122408:4),
 bind!(1225,S,Fox,Ally,All,[6,1,2],"狐祈、降防与超击破",122508:2),
 bind!(1301,H,Besotted,Ally,All,[1,2,2],"酩酊、攻击治疗与强化普攻",130108:3),
 bind!(1302,G,Beauty,All,All,[1,2,3],"双档终结技、弹射",130214:4),
 bind!(1304,S,Wager,Team,Enemy,[4,4,5],"叠盾、盲注与追击"),
 bind!(1305,D,Deduction,Enemy,Enemy,[1,2,3],"负面状态判定、智者追击"),
 bind!(1307,D,Arcana,Blast,All,[5,4,8],"奥迹叠层、减防"),
 bind!(1308,D,Crimson,Blast,All,[3,7,2],"残梦、集真赤、终结技"),
 bind!(1310,D,Combustion,Enemy,Team,[4,4,4],"耗血回能、完全燃烧、超击破",131008:2,131009:7),
 bind!(1312,G,Porter,Blast,Bounce,[3,5,2],"耗点充能、弹射冻结"),
 bind!(1313,S,Beatified,Other,Other,[4,4,2],"角色和召唤物拉条、回能"),
 bind!(1314,G,Debt,Ally,All,[4,3,5],"收债人、当品与追击"),
 bind!(1315,D,Duel,Enemy,Enemy,[3,3,6],"对峙、强化普攻与植入",131508:1),
 bind!(1317,G,Sealform,All,Team,[1,3,6],"结印与强化普攻",131708:4,131712:1),
 bind!(1321,S,Dance,Blast,All,[3,3,5],"结界、败谢与超击破"),
 bind!(1401,G,Interpret,Blast,All,[2,6,6],"解读与灵感战技",140109:3),
 bind!(1402,D,Weaver,Team,Team,[3,6,6],"衣匠、至高之姿与连携",140208:4,1140201:3,1140203:3),
 bind!(1403,S,Oracle,Team,All,[2,4,1],"神启、结界与终结技追击"),
 bind!(1404,D,Vendetta,Blast,Blast,[3,5,5],"血仇、强化战技与免死",140409:3,140411:3),
 bind!(1405,G,Sublime,Bounce,All,[3,1,3],"植入、升华与额外战技"),
 bind!(1406,S,Patron,Blast,Blast,[6,4,4],"老主顾、追击与伤害记录"),
 bind!(1407,D,Newbud,Blast,Team,[3,5,4],"生命流失、新蕊与死龙",140709:3,1140701:1,1140712:4),
 bind!(1408,D,Coreflame,Blast,All,[3,4,4],"火种、变身与独立回合",140808:3,140811:5),
 bind!(1409,H,Rainbow,Team,Team,[4,7,5],"群疗、小伊卡与治疗转伤",1140901:2,1140903:5),
 bind!(1410,S,Ocean,All,All,[4,6,5],"持续伤害与结界"),
 bind!(1412,S,Merit,Ally,All,[5,2,4],"军功、爵位与技能追加"),
 bind!(1413,D,Midnight,Team,All,[6,4,7],"忆质与长夜自毁",1141301:4,1141307:3),
 bind!(1414,S,Comrade,Ally,All,[4,8,6],"同袍、叠盾与龙灵"),
 bind!(1415,S,Recollection,Team,Team,[3,4,5],"未来、追忆与界外",141508:3,1141501:2,1141502:3),
 bind!(1501,D,Stream,Team,All,[5,3,4],"直播互动、礼物与欢愉弹射",150108:2,150120:4,150109:5),
 bind!(1502,S,Fortune,Team,Team,[3,5,1],"笑点、额外时刻",150220:6),
 bind!(1503,H,Learning,Team,Other,[3,8,5],"深度学习、治疗与抵御",150308:5,150320:4),
 bind!(1504,D,Bait,Enemy,Enemy,[5,4,7],"饲饵、婪酣与追击"),
 bind!(1505,D,Vixen,Blast,All,[4,4,8],"狐狸老师与欢愉追击",150520:2),
 bind!(1506,D,Highscore,All,Team,[2,7,6],"隐藏分与强化弹射",150608:8,150620:1,150621:2),
 bind!(1507,S,Wrath,All,Team,[4,8,2],"耗血结界、无量忿怒与追击",150708:1,150709:1,150714:1),
 bind!(1508,D,Gems,Enemy,Enemy,[1,6,6],"宝石与强化战技",150809:8),
 bind!(1509,D,Treasury,Blast,All,[7,3,4],"兴致、黄金律与弹射"),
 bind!(1510,S,Assist,Team,All,[2,10,3],"助战技与源能",151008:3,151009:3,151014:2),
 bind!(1511,S,Wish,Other,All,[6,6,11],"愿力、令使、欢愉负债与阿哈时刻",151120:2,151131:3),
 bind!(1512,S,Fever,Team,Other,[2,4,9],"晴空乐手、特邀嘉宾与气氛",1151201:2,1151203:10,1151205:1),
 bind!(1513,D,Toast,All,All,[3,5,7],"热意与强化弹射",151320:3,151321:4),
 bind!(1514,D,Shark,Blast,All,[5,2,3],"咬合力与强化普攻",151408:3,151418:2),
 bind!(1515,S,Syncopation,Team,All,[3,4,3],"切分音和普攻附伤",151508:1,151512:2),
 bind!(8001,D,Bat,Blast,Enemy,[1,3,2],"扩散与单体终结技"),
 bind!(8002,D,Bat,Blast,Enemy,[1,3,2],"扩散与单体终结技"),
 bind!(8003,S,Magma,Team,All,[3,2,4],"群盾、嘲讽与强化普攻",800308:2),
 bind!(8004,S,Magma,Team,All,[3,2,4],"群盾、嘲讽与强化普攻",800408:2),
 bind!(8005,S,Backup,Bounce,Team,[2,3,1],"弹射、伴舞和超击破"),
 bind!(8006,S,Backup,Bounce,Team,[2,3,1],"弹射、伴舞和超击破"),
 bind!(8007,S,Mem,Team,All,[2,2,4],"迷迷充能与声援",1800701:3,1800707:3),
 bind!(8008,S,Mem,Team,All,[2,2,4],"迷迷充能与声援",1800701:3,1800707:3),
 bind!(8009,S,Punchline,All,Ally,[2,6,3],"笑点与单人欢愉技",800920:3),
 bind!(8010,S,Punchline,All,Ally,[2,6,3],"笑点与单人欢愉技",801020:3),
];
pub(super) fn lookup(id: &str) -> Option<&'static Binding> {
    RULES
        .binary_search_by_key(&id, |r| r.id)
        .ok()
        .map(|n| &RULES[n])
}
pub(super) fn cap(c: &star_domain::CharacterDefinition) -> Result<u32, Invalid> {
    match (c.id.as_str(), c.energy_cap) {
        ("1407", None) => Ok(34000),
        (_, Some(n)) if n > 0 => Ok(n),
        _ => Err(Invalid::Definition),
    }
}
impl Binding {
    pub fn compile(&self, input: &CharacterInputs) -> Result<Vec<f64>, Invalid> {
        let mut out = vec![];
        let sizes = match self.rule {
            Stream => [4, 6, 2],
            Highscore => [5, 4, 1],
            Wish => [3, 2, 5],
            Fortune => [5, 4, 0],
            Toast => [5, 5, 5],
            Punchline => [4, 1, 1],
            Wager => [3, 0, 0],
            Duel => [4, 0, 0],
            Combustion => [0, 4, 3],
            Arcana => [0, 0, 2],
            Syncopation => [5, 0, 2],
            Vixen => [5, 0, 1],
            Bait => [0, 3, 2],
            Gems => [3, 0, 0],
            Treasury => [0, 2, 5],
            Deduction => [3, 3, 3],
            Gravity => [3, 1, 1],
            Learning => [6, 4, 1],
            Crimson => [2, 2, 5],
            Fever => [5, 3, 2],
            Wrath => [2, 3, 3],
            Interpret => [0, 4, 0],
            Sublime => [0, 2, 0],
            Beatified | Bow | Debt | Comrade => [0, 1, 0],
            Resonance => [1, 0, 0],
            Weaver => [0, 0, 1],
            Recollection => [0, 0, 4],
            Rainbow => [3, 0, 5],
            _ => [0; 3],
        };
        if input.traces.iter().zip(sizes).any(|(row, n)| row.len() < n) {
            return Err(Invalid::Definition);
        }
        if matches!(self.rule, Stream | Punchline | Learning)
            && input.traces[0][if self.rule == Learning { 2 } else { 1 }] <= 0.
        {
            return Err(Invalid::Definition);
        }
        if (self.rule == Combustion && input.traces[2][1] <= 0.)
            || (self.rule == Syncopation && input.traces[0][2] <= 0.)
            || (self.rule == Rainbow && input.traces[2][2] <= 0.)
        {
            return Err(Invalid::Definition);
        }
        for &(key, n) in self.extra {
            let row = input
                .linked
                .get(&key.to_string())
                .ok_or(Invalid::Definition)?;
            if row.params.len() != n {
                return Err(Invalid::Definition);
            }
            out.extend_from_slice(&row.params);
        }
        if self.rule == Wish && out[2..5].iter().any(|&v| !(0.0..=1.0).contains(&v)) {
            return Err(Invalid::Definition);
        }
        if matches!(self.rule, Debt | Oracle | Fortune | Arcana)
            && input.skills.basic.params.len() < 2
        {
            return Err(Invalid::Definition);
        }
        Ok(out)
    }
}
