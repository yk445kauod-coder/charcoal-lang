import { useState } from 'react'
import {
  ChevronDown,
  ChevronRight,
  FileCode2,
  FilePlus2,
  Folder,
  FolderOpen,
  FolderPlus,
  Trash2,
} from 'lucide-react'
import type { TreeNode } from '../types'

type Props = {
  tree: TreeNode[]
  activePath?: string
  onOpen: (path: string) => void
  onCreate: (kind: 'file' | 'dir') => void
  onDelete: (path: string) => void
}

function NodeRow({
  node,
  depth,
  activePath,
  onOpen,
  onDelete,
}: {
  node: TreeNode
  depth: number
  activePath?: string
  onOpen: (path: string) => void
  onDelete: (path: string) => void
}) {
  const [open, setOpen] = useState(true)
  const isDir = node.kind === 'dir'
  const active = node.path === activePath

  return (
    <div>
      <div
        className={`tree-row ${active ? 'active' : ''}`}
        style={{ paddingInlineStart: 8 + depth * 14 }}
        onClick={() => (isDir ? setOpen((value) => !value) : onOpen(node.path))}
      >
        <span className="tree-chevron">
          {isDir ? (
            open ? (
              <ChevronDown size={14} />
            ) : (
              <ChevronRight size={14} />
            )
          ) : null}
        </span>
        {isDir ? (
          open ? (
            <FolderOpen size={16} className="tree-icon folder" />
          ) : (
            <Folder size={16} className="tree-icon folder" />
          )
        ) : (
          <FileCode2
            size={16}
            className={`tree-icon ${node.name.endsWith('.cortex') ? 'cortex' : ''}`}
          />
        )}
        <span className="tree-name">{node.name}</span>
        {!isDir && (
          <button
            className="tree-delete"
            title="حذف"
            onClick={(event) => {
              event.stopPropagation()
              onDelete(node.path)
            }}
          >
            <Trash2 size={13} />
          </button>
        )}
      </div>
      {isDir &&
        open &&
        node.children?.map((child) => (
          <NodeRow
            key={child.path}
            node={child}
            depth={depth + 1}
            activePath={activePath}
            onOpen={onOpen}
            onDelete={onDelete}
          />
        ))}
    </div>
  )
}

export function FileTree({ tree, activePath, onOpen, onCreate, onDelete }: Props) {
  return (
    <section className="sidebar-section">
      <div className="sidebar-heading">
        <span>المشروع</span>
        <div className="sidebar-heading-actions">
          <button className="icon-btn small" title="ملف جديد" onClick={() => onCreate('file')}>
            <FilePlus2 size={15} />
          </button>
          <button className="icon-btn small" title="مجلد جديد" onClick={() => onCreate('dir')}>
            <FolderPlus size={15} />
          </button>
        </div>
      </div>
      <div className="tree">
        {tree.length === 0 ? (
          <p className="muted small">لا توجد ملفات بعد.</p>
        ) : (
          tree.map((node) => (
            <NodeRow
              key={node.path}
              node={node}
              depth={0}
              activePath={activePath}
              onOpen={onOpen}
              onDelete={onDelete}
            />
          ))
        )}
      </div>
    </section>
  )
}
