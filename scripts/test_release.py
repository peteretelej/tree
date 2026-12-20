import json
import os
import unittest
from unittest.mock import patch

with patch.dict(
    os.environ, GITHUB_REPOSITORY="owner/tree", GITHUB_REF_NAME="v1.2.3",
    GITHUB_SHA="a" * 40, GITHUB_RUN_ID="42", clear=True,
):
    import release


class PublishTest(unittest.TestCase):
    def setUp(self):
        self.target = {"type": "commit", "sha": release.commit}
        self.record = {
            "id": 7, "tag_name": release.tag, "draft": False, "prerelease": False,
            "body": release.marker + "\nNotes", "author": {"login": release.bot},
        }
        self.assets = [
            {"name": path.name, "id": i, "size": i, "digest": f"sha256:{i:064x}",
             "uploader": {"login": release.bot}, "state": "uploaded", "label": None}
            for i, path in enumerate(release.files(), 1)
        ]
        manifest = {a["name"]: [a["size"], a["digest"]] for a in self.assets}
        verified = json.dumps({"id": 7, "assets": manifest})
        self.enterContext(patch.dict(os.environ, VERIFIED_DRAFT=verified, clear=True))
        self.enterContext(patch.object(release, "api", self.api))
        self.patches = 0
        self.lose_response = False

    def api(self, endpoint, *args):
        if endpoint == f"repos/{release.repo}/git/ref/tags/{release.tag}":
            return {"object": self.target}
        if endpoint == release.releases and args == ("--paginate", "--slurp"):
            return [[self.record]]
        if endpoint == f"{release.releases}/7/assets" and args == ("--paginate", "--slurp"):
            return [self.assets]
        if endpoint == f"{release.releases}/7" and args == ("-X", "PATCH", "-F", "draft=false"):
            self.patches += 1
            self.record["draft"] = False
            if self.lose_response:
                raise TimeoutError("response lost after publication")
            return self.record
        self.fail((endpoint, args))

    def test_publish_verified_draft(self):
        self.record["draft"] = True
        release.publish()
        self.assertEqual(self.patches, 1)

    def test_retry_after_lost_response_does_not_publish_twice(self):
        self.record["draft"] = True
        self.lose_response = True
        with self.assertRaises(TimeoutError):
            release.publish()
        release.publish()
        self.assertEqual(self.patches, 1)

    def test_retry_rejects_changed_release(self):
        for change in (
            {"id": 8}, {"tag_name": "v1.2.2"}, {"body": "different run"},
            {"author": {"login": "other"}}, {"draft": 0}, {"prerelease": True},
        ):
            with self.subTest(change=change), patch.dict(self.record, change):
                with self.assertRaises(SystemExit):
                    release.publish()
        self.target["sha"] = "b" * 40
        with self.assertRaises(SystemExit):
            release.publish()
        self.assertEqual(self.patches, 0)

    def test_retry_rechecks_assets(self):
        for change in ({"digest": "changed"}, {"size": 0}, {"uploader": {"login": "other"}}):
            with self.subTest(change=change), patch.dict(self.assets[-1], change):
                with self.assertRaises(SystemExit):
                    release.publish()
        self.assets.pop()
        with self.assertRaises(SystemExit):
            release.publish()
        self.assertEqual(self.patches, 0)

    def test_draft_preparation_rejects_published_release(self):
        with self.assertRaises(SystemExit):
            release.find_draft()

    def test_draft_preparation_requires_a_stable_release(self):
        self.record["draft"] = True
        self.assertEqual(release.find_draft(), self.record["id"])
        for value in (True, None, 0):
            with self.subTest(prerelease=value), patch.dict(self.record, prerelease=value):
                with self.assertRaisesRegex(SystemExit, "Unexpected prerelease"):
                    release.find_draft()


if __name__ == "__main__":
    unittest.main()
