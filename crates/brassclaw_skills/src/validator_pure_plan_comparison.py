# Reuse the unchanged comparison export after the actual preceding plan rule.
def compare_review_pure_behavior_after_plan(inputs):
    coverage = inputs['coverage']
    if type(coverage) is not dict or set(coverage) != {'rule_id', 'ok', 'errors'} or coverage['rule_id'] != 'python_pure_behavior_plan':
        raise ValueError('original plan rule result required')
    if type(coverage['ok']) is not bool or type(coverage['errors']) is not list or any(type(error) is not str or not error for error in coverage['errors']) or (coverage['ok'] and coverage['errors']) or (not coverage['ok'] and not coverage['errors']):
        raise ValueError('consistent actual plan rule result required')
    if not coverage['ok']:
        return {'rule_id': 'python_pure_behavior_comparison', 'ok': False,
                'errors': ['review plan is incomplete; candidate comparison was not performed']}
    return compare_review_pure_behavior({'subject_json': inputs['subject_json'],
        'plan_json': inputs['plan_json'], 'observations_json': inputs['observations_json']})
