# Actual V053 text-column constraints, not runtime resource budgets.
_CATALOGUE_NAME_MAX_CHARS = 256
_CATALOGUE_DESCRIPTION_MAX_CHARS = 1024


def _validator_catalogue_uuid(value):
    if type(value) is not str:
        return None
    parts = value.lower().split("-")
    # Canonical UUID transport groups; comparison does not rewrite saved data.
    if [len(part) for part in parts] != [8, 4, 4, 4, 12]:
        return None
    digits = "".join(parts)
    if any(char not in "0123456789abcdef" for char in digits) or not any(char != "0" for char in digits):
        return None
    return "-".join(parts)


def check_review_catalogue_structure(inputs):
    subject, entries = _validator_review_subject(inputs)
    candidate = subject["candidate"]
    if candidate["reference"]["class_code"] != 23:
        raise ValueError("ExtensionCatalogue subject required")
    document = candidate["revision"]["document"]
    errors = []
    for field in ["name", "version", "overview_doc"]:
        value = document.get(field)
        if type(value) is not str or not value.strip():
            errors.append("catalogue." + field + ": nonblank text required")
    if type(document.get("name")) is str and len(document["name"]) > _CATALOGUE_NAME_MAX_CHARS:
        errors.append("catalogue.name: exceeds stored column contract")
    description = document.get("description")
    if type(description) is not str or len(description) > _CATALOGUE_DESCRIPTION_MAX_CHARS:
        errors.append("catalogue.description: stored text contract required")
    for field in ["content", "preload", "input_contract", "result_contract", "invocations", "steps", "step_descriptions", "variants", "input_layouts", "validator_coverage", "validates_class_code"]:
        if field in document:
            errors.append("catalogue.document: executable component fields are not catalogue columns")
    if "prior_knowledge_content" in document and document["prior_knowledge_content"] is not None and type(document["prior_knowledge_content"]) is not str:
        errors.append("catalogue.prior_knowledge_content: text or null required")
    if "override_prompt_creation" in document and type(document["override_prompt_creation"]) is not bool:
        errors.append("catalogue.override_prompt_creation: boolean required")

    groups = document.get("task_groups")
    if type(groups) is not list:
        errors.append("catalogue.task_groups: list required")
    else:
        names = set()
        for group in groups:
            if type(group) is not dict or type(group.get("group_name")) is not str or not group["group_name"].strip():
                errors.append("catalogue.task_groups: named objects required")
                continue
            if group["group_name"] in names:
                errors.append("catalogue.task_groups: duplicate group name")
            names.add(group["group_name"])
            for field in ["description", "summary"]:
                if field in group and (type(group[field]) is not str or not group[field].strip()):
                    errors.append("catalogue.task_groups: descriptive fields require nonblank text")
            if "recipe_ids" in group:
                values = group["recipe_ids"]
                if type(values) is not list or any(type(value) is not str or not value.strip() for value in values):
                    errors.append("catalogue.task_groups: Recipe names require a text list")
                elif len(set(values)) != len(values):
                    errors.append("catalogue.task_groups: duplicate Recipe name")
    # Task-group Recipe names and opaque intent_index remain documentation.
    # This check neither resolves names as UUIDs nor creates matching entries.
    children = document.get("child_component_ids")
    if type(children) is not list:
        errors.append("catalogue.child_component_ids: list required")
    else:
        available = {_validator_catalogue_uuid(entry["reference"]["uuid"]) for entry in entries[1:]}
        root = _validator_catalogue_uuid(candidate["reference"]["uuid"])
        seen = set()
        for child in children:
            identity = _validator_catalogue_uuid(child)
            if identity is None or identity == root or identity in seen:
                errors.append("catalogue.child_component_ids: distinct non-self UUIDs required")
            elif identity not in available:
                errors.append("catalogue.child_component_ids: exact retained context missing")
            seen.add(identity)
    # Context membership authenticates no dependency approval; those pins and
    # semantic/workflow coherence remain with the qualified review owner.
    return {"rule_id": "catalogue_structure", "ok": not errors, "errors": errors}
