use crate::enums::card_type_enum::CardTypeEnum;

pub fn swap_type<E>(
    r#type: CardTypeEnum,
    stunned: bool,
    enabled: bool,
    is_present: impl FnOnce() -> Result<bool, E>,
) -> Result<CardTypeEnum, E> {
    if enabled
        && !stunned
        && (r#type == CardTypeEnum::Buster || r#type == CardTypeEnum::Quick)
        && is_present()?
    {
        Ok(CardTypeEnum::Arts)
    } else {
        Ok(r#type)
    }
}
