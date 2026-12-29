//! Compile locked character inputs. Runtime rules are independent of character IDs.
use super::*;
use star_domain::{equipment::Stat::*, Element, Path};
use star_engine::{Event, Kit, Op, Resource, Shape, Unit};
mod gear;
pub(crate) use gear::{card_coverage, known_set, Worn};

fn resource(u: &Unit) -> Option<Resource> {
    use Event::*;
    use Op::*;
    let [_, s, b, t] = &u.params;
    let (key, label, cap, events) = match u.kit {
        Kit::Haste => (
            "charging",
            "蓄能",
            t[1] as u16,
            vec![
                (Targets, Add(1)),
                (Decay, Add(i32::from(u.rank >= 6) - t[2] as i32)),
            ],
        ),
        Kit::Follow => (
            "charge",
            "追击充能",
            t[1] as u16,
            vec![(Breaks, Add(1)), (Release, Set(0))],
        ),
        Kit::Sword => (
            "sword",
            "剑势增伤层数",
            u.trace[1][1] as u16,
            vec![(SwordProc, Add(1))],
        ),
        Kit::Ice if u.rank >= 2 => ("spin", "追击暴击层数", 5, vec![(Follow, Add(1))]),
        Kit::Burn => (
            "enhanced",
            "强化战技",
            1,
            vec![(Ult, Set(1)), (Skill, Set(0))],
        ),
        Kit::Lord => (
            "segments",
            "神君段数",
            t[5] as u16,
            vec![
                (Skill, Add(s[1] as i32)),
                (Ult, Add(b[1] as i32)),
                (SummonEnd, Set(t[3] as u16)),
            ],
        ),
        Kit::Dragon => (
            "squama",
            "逆鳞",
            b[3] as u16,
            vec![(Ult, Add(b[2] as i32)), (Release, Add(-1))],
        ),
        Kit::Ward => (
            "ward",
            "禳命回合",
            t[0] as u16,
            vec![(Skill, Set(t[0] as u16)), (Decay, Add(-1))],
        ),
        Kit::Chorus => (
            "concerto",
            "协奏",
            1,
            vec![(Ult, Set(1)), (SummonEnd, Set(0))],
        ),
        Kit::Incense => (
            "fuyuan",
            "浮元剩余行动",
            t[4] as u16,
            vec![(Skill, Add(t[6] as i32)), (SummonEnd, Add(-1))],
        ),
        _ => return None,
    };
    let charge = u.kit == Kit::Follow;
    let lord = u.kit == Kit::Lord;
    Some(Resource {
        key,
        label,
        cap,
        events,
        charge,
        initial: if lord {
            t[3] as u16
        } else if u.kit == Kit::Ward {
            u.trace[0][0] as u16
        } else {
            charge as u16
        },
        clock: match u.kit {
            Kit::Lord => Some((t[0], t[2])),
            Kit::Chorus => Some((b[1], 0.)),
            Kit::Incense => Some((t[0], 0.)),
            _ => None,
        },
    })
}
impl Entry {
    pub(crate) fn unit(
        &self,
        variant: usize,
        rank: u8,
        model: u32,
        stack: bool,
        worn: Option<&Worn<'_>>,
    ) -> Result<(Unit, Value), Invalid> {
        use Kit::*;
        use Shape::*;
        let input = if rank == 0 {
            &self.input
        } else {
            self.ranks
                .get(rank as usize - 1)
                .ok_or(Invalid::Definition)?
        };
        let c = &input.definition;
        let id = c.id.as_str();
        let p = if let Some(g) = worn {
            &g.build.stats
        } else {
            self.panels.get(variant).ok_or(Invalid::Definition)?
        };
        let (kit, skill, ult, lens) = match id {
            "1002" => (Wind, Enemy, Enemy, [4, 2, 2, 2, 3, 1]),
            "1105" => (Doctor, Ally, Team, [5, 2, 2, 1, 1, 1]),
            "1013" => (Ice, All, All, [3, 1, 2, 1, 1, 1]),
            "1103" => (Shock, Blast, All, [5, 2, 1, 1, 1, 2]),
            "1106" => (Shred, Enemy, All, [2, 4, 1, 1, 1, 1]),
            "1202" => (Energy, Ally, Ally, [4, 3, 1, 1, 1, 1]),
            "1206" => (Sword, Enemy, Enemy, [3, 4, 2, 2, 2, 1]),
            "1110" => (Medic, Ally, Team, [6, 3, 5, 1, 1, 1]),
            "1009" => (Haste, Bounce, Team, [1, 2, 3, 3, 1, 1]),
            "1109" => (Burn, Enemy, Enemy, [4, 1, 2, 1, 1, 2]),
            "1003" => (Follow, Blast, All, [2, 2, 2, 3, 1, 2]),
            "1101" => (Advance, Other, Team, [4, 4, 1, 0, 2, 1]),
            "1102" => (Resurge, Enemy, Enemy, [3, 1, 2, 2, 1, 1]),
            "1303" => (Break, Team, Team, [3, 5, 2, 1, 1, 4]),
            "1204" if model >= 2 => (Lord, All, All, [2, 2, 6, 2, 1, 2]),
            "1217" if model >= 3 => (Ward, Ally, Team, [5, 3, 7, 1, 1, 1]),
            "1306" if model >= 3 => (Mask, Ally, Team, [4, 4, 4, 1, 0, 4]),
            "1309" if model >= 3 => (Chorus, Team, Team, [2, 6, 2, 1, 1, 1]),
            "1222" if model >= 3 => (Incense, All, All, [4, 6, 8, 4, 1, 2]),
            "1213" if model >= 3 => (Dragon, Enemy, Blast, [2, 4, 2, 1, 1, 1]),
            _ if model == 4 => {
                let r = roster4::lookup(id).ok_or(Invalid::Definition)?;
                (Rules(r.rule), r.skill, r.ult, r.lens)
            }
            _ => return Err(Invalid::Definition),
        };
        let s = &input.skills;
        let tr = &input.traces;
        let params = [&s.basic, &s.skill, &s.ult, &s.talent].map(|x| x.params.clone());
        if params[0].is_empty()
            || params[1..]
                .iter()
                .chain(tr)
                .zip(lens)
                .any(|(x, n)| x.len() < n)
            || (matches!(kit, Burn | Dragon) && input.enhanced.len() < 5)
        {
            return Err(Invalid::Definition);
        }
        let card = gear::card_rule(p, model)?;
        let m = &p.mods;
        let mut u = Unit {
            id: id.into(),
            kit,
            shapes: [Enemy, skill, ult],
            params,
            element: c.element,
            rank,
            trace: tr.clone(),
            enhanced: input.enhanced.clone(),
            resource: None,
            path: c.path,
            initial_sp: worn.map_or(0, |g| g.build.initial_sp),
            resistance: m.get(StatusResistanceBase),
            all_damage: m.get(AllDamageTypeAddedRatio),
            four: if model >= 2 && worn.is_none() { 102 } else { 0 },
            sets: vec![],
            card,
            cp: p.cone_params.clone(),
            hp: p.hp,
            atk: p.atk,
            base_atk: p.base_atk,
            base_hp: p.base_hp,
            spd: p.spd,
            base_spd: p.base_spd,
            passive: 0.,
            cap: roster4::cap(c)?.into(),
            taunt: p.taunt,
            crit: p.crit_rate,
            cd: p.crit_dmg,
            opening: worn.map_or(0., |g| g.build.opening_crit),
            crit_turns: worn.map_or(0., |g| g.build.crit_turns as f64),
            regen: 1. + m.get(SPRatioBase),
            heal: m.get(HealRatioBase),
            hit: m.get(StatusProbabilityBase),
            elation: m.get(ElationDamageAddedRatioBase),
            be: m.get(BreakDamageAddedRatioBase),
            bonus: m.get(c.element.bonus()),
            basic_bonus: p.basic_bonus,
            start: 0.,
            turn: 0.,
            station: if model >= 2 { p.station } else { 0. },
            thunder: m.get(ThunderAddedRatio),
            skill: 0.,
            ult: 0.,
            follow: 0.,
            debuff: 0.,
            armor: p.def,
            base_def: p.base_def,
            warrior: matches!(c.path, Path::Warrior | Path::Knight),
            healer: self.role == "治疗",
            support: self.role == "辅助",
        };
        let mut display = self.public[variant].clone();
        if model == 4 && worn.is_none() && gear::new_card(card).is_some() {
            display["coverage"]["cone"] = "部分条件".into();
        }
        if let Some(g) = worn {
            g.display(&mut u, model, &mut display)?;
        }
        if model == 1 {
            display["coverage"] = Value::Null;
            u.hit += 1.;
            u.bonus += u.all_damage;
            u.thunder += u.all_damage;
            if stack {
                u.basic_bonus += 0.5;
            }
            if worn.is_none() {
                display["warnings"] = json!([
                    "Set 301: static properties only",
                    format!("Cone {}: static properties only", p.cone_id)
                ]);
            }
            return Ok((u, display));
        }
        let [_, skill, ult, talent] = &mut u.params;
        match kit {
            Doctor => {
                u.heal += tr[1][0];
                skill[2] += tr[2][0]
            }
            Ice => skill[2] += tr[0][0],
            Shock => {
                skill[2] += tr[0][0];
                u.start = tr[1][0]
            }
            Energy => {
                u.basic_bonus += tr[1][0];
                u.turn = tr[2][0];
                if rank >= 4 {
                    skill[0] += 0.2
                }
                if rank >= 6 {
                    ult[0] += 10.
                }
            }
            Wind => {
                if rank >= 2 {
                    talent[1] -= 1.
                }
                if rank >= 6 {
                    skill[1] += 0.08
                }
            }
            Advance if rank >= 6 => skill[2] += 1.,
            Sword if rank >= 4 => u.be += 0.4,
            Lord => u.start = tr[1][0],
            Burn if rank >= 2 => skill[2] += 1.,
            Medic => talent[0] += tr[2][0],
            Break => {
                u.turn = tr[1][0];
                if rank >= 6 {
                    ult[1] += 1.;
                    talent[1] += 2.
                }
            }
            _ => (),
        }
        if kit == Dragon {
            u.start = tr[0][0];
        }
        gear::bonuses(&mut u);
        if stack {
            u.basic_bonus += 0.5;
        }
        u.resource = resource(&u);
        if rank > 0 {
            display["eidolon"] = rank.into();
            let cg = u8::from(c.rarity == 5) * (1 + rank);
            display["characterGold"] = cg.into();
            display["gold"] = json!(cg as u64 + display["coneGold"].as_u64().unwrap());
            display["coverage"]["levels"] = json!({"basic":s.basic.level,"skill":s.skill.level,"ult":s.ult.level,"talent":s.talent.level});
            let missing = match kit {
                Shred | Medic if rank >= 2 => Some(2),
                Resurge if rank >= 6 => Some(6),
                _ => None,
            };
            if let Some(n) = missing {
                display["coverage"]["missing"] = json!([n]);
                display["warnings"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(format!("未模拟星魂：{n}")));
            }
        }
        if let Rules(rule) = kit {
            let r = roster4::lookup(id).ok_or(Invalid::Definition)?;
            u.enhanced = r.compile(input)?;
            if matches!(
                rule,
                star_engine::Rule::Oracle | star_engine::Rule::Debt | star_engine::Rule::Fortune
            ) {
                u.shapes[0] = Blast;
            }
            use star_engine::Rule;
            let covered: &[u8] = match rule {
                Rule::Highscore | Rule::Stream => &[1, 2],
                Rule::Crimson => &[1, 2],
                _ => &[],
            };
            let omitted: Vec<_> = [1, 2, 4, 6]
                .into_iter()
                .filter(|&n| n <= rank && !covered.contains(&n))
                .collect();
            display["coverage"]["missing"] = json!(omitted);
            let warnings = display["warnings"]
                .as_array_mut()
                .ok_or(Invalid::Definition)?;
            let limit = format!(
                "模型4·原版核心近似：{}；不含秘技，部分星魂和联动未覆盖，分段、削韧与时序未校准",
                r.scope
            );
            if !warnings.contains(&json!(limit)) {
                warnings.push(json!(limit));
            }
            let detail=match rule {
                Rule::Stream=>Some("互动礼物按近似概率和保底；E1 笑点与穿透、E2 额外回合与爆点已接入"),
                Rule::Highscore=>Some("E1 易伤与退场留分、E2 额外回合与增益延长已接入；耗点开盒初始 100%，成功后乘技能衰减系数。炸蛋、味豆随战技点、隐藏分减少而增权，具体权重为近似，跨波时序未实测"),
                Rule::Crimson=>Some("E1 负面暴击、E2 深渊与回合补印已接入；溢出按终结技后全部返还"),
                Rule::Vixen=>Some("终结技按 240 费用、480 容量；开局预充与初始好活不互转，战中转化及到期回收待实测"),
                Rule::Wrath=>Some("结界增伤暂按团队加成、有其他虚无时强化终结技，否则强化自身；作用范围待实测"),
                Rule::Wish=>Some("战技仅可授予其他存活队友；治疗和护盾共用一次愿力，终结技后重置。欢愉负债按敌方实例记录，特殊共享血池及变体切换未校准"),
                _=>None,
            };
            if let Some(text) = detail {
                warnings.push(json!(text));
            }
            u.cap = match rule {
                star_engine::Rule::Recollection => u.params[3][2],
                star_engine::Rule::Wish => u.params[3][10],
                star_engine::Rule::Highscore => u.params[3][0] + u.params[3][1],
                star_engine::Rule::Wrath => {
                    u.cap + *u.trace[0].get(1).ok_or(Invalid::Definition)?
                }
                _ => u.cap,
            };
            if u.special() || rule == star_engine::Rule::Wrath {
                display["energy_cap"] = json!(u.cap as u32);
            }
        }
        if matches!(kit, Ward | Mask | Chorus | Incense | Dragon) {
            let omitted: Vec<_> = [1, 2, 4, 6].into_iter().filter(|n| *n <= rank).collect();
            display["coverage"]["missing"] = json!(omitted);
            let warnings = display["warnings"]
                .as_array_mut()
                .ok_or(Invalid::Definition)?;
            let limit = match kit {
                Dragon => {
                    "强化普攻合并选档与攻击，逐段均分总倍率和削韧；不模拟秘技、控制或跨动作叠层"
                }
                Ward => "原版禳命；不模拟控制、净化与强化形态",
                Mask => "原版技能；不模拟强化形态及秘技",
                Chorus => "协奏攻击加成按施放时快照，附伤按每次攻击每目标一次",
                _ => "浮元削韧与急救时序按模型约定，不模拟净化",
            };
            if !warnings.contains(&json!(limit)) {
                warnings.push(json!(limit));
            }
            if !omitted.is_empty() {
                warnings.push(json!(format!("仅计技能加级，未模拟特殊星魂：{omitted:?}")));
            }
        }
        Ok((u, display))
    }
}

pub(crate) fn prepare(team: &mut [Unit], model: u32) -> Result<(), Invalid> {
    gear::prepare(team, model)
}
