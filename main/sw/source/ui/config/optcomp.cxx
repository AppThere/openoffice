/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"
#ifdef SW_DLLIMPLEMENTATION
#undef SW_DLLIMPLEMENTATION
#endif

#include "optcomp.hxx"

#include "docsh.hxx"
#include "swmodule.hxx"
#include "swtypes.hxx"
#include "uiitems.hxx"
#include "view.hxx"
#include "wrtsh.hxx"

#include "optcomp.hrc"
#include "globals.hrc"
#include <tools/urlobj.hxx>
#ifndef _UTL__HXX_
#include <unotools/configmgr.hxx>
#endif
#include <vcl/msgbox.hxx>
#include <sfx2/docfile.hxx>
#include <sfx2/docfilt.hxx>
#include <sfx2/fcontnr.hxx>
#include <IDocumentSettingAccess.hxx>

using namespace ::com::sun::star::beans;
using namespace ::com::sun::star::document;
using namespace ::com::sun::star::uno;
using ::rtl::OUString;
using namespace ::std;

#define ASCII_STR(s)		OUString( RTL_CONSTASCII_USTRINGPARAM( s ) )
#define DEFAULT_ENTRY		COMPATIBILITY_DEFAULT_NAME
#define USER_ENTRY			ASCII_STR( "_user" )
#define BUTTON_BORDER		2

// struct CompatibilityItem ----------------------------------------------


// -----------------------------------------------------------------------

IMPL_LINK( SwCompatibilityOptPage, SelectHdl, ListBox*, EMPTYARG )
{
	sal_uInt16 nPos = m_aFormattingLB.GetSelectEntryPos();
	sal_uLong nOptions = (sal_uLong)(void*)m_aFormattingLB.GetEntryData( nPos );
	SetCurrentOptions( nOptions );

	return 0;
}

// -----------------------------------------------------------------------


// -----------------------------------------------------------------------

void SwCompatibilityOptPage::SetCurrentOptions( sal_uLong nOptions )
{
	sal_uLong nCount = m_aOptionsLB.GetEntryCount();
	DBG_ASSERT( nCount <= 32, "SwCompatibilityOptPage::Reset(): entry overflow" );
	for ( sal_uInt16 i = 0; i < nCount; ++i )
	{
		sal_Bool bChecked = ( ( nOptions & 0x00000001 ) == 0x00000001 );
		m_aOptionsLB.CheckEntryPos( i, bChecked );
		nOptions = nOptions >> 1;
	}
}

// -----------------------------------------------------------------------

sal_uLong SwCompatibilityOptPage::GetDocumentOptions() const
{
	sal_uLong nRet = 0;
	if ( m_pWrtShell )
	{
        const IDocumentSettingAccess& rIDocumentSettingAccess = *m_pWrtShell->getIDocumentSettingAccess();
        nRet = convertBools2Ulong_Impl(
                rIDocumentSettingAccess.get(IDocumentSettingAccess::USE_VIRTUAL_DEVICE) == sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::PARA_SPACE_MAX) != sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::PARA_SPACE_MAX_AT_PAGES) != sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::TAB_COMPAT) == sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::ADD_EXT_LEADING) == sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::OLD_LINE_SPACING) != sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::ADD_PARA_SPACING_TO_TABLE_CELLS) != sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::USE_FORMER_OBJECT_POS) != sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::USE_FORMER_TEXT_WRAPPING) != sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::CONSIDER_WRAP_ON_OBJECT_POSITION) != sal_False,
                rIDocumentSettingAccess.get(IDocumentSettingAccess::DO_NOT_JUSTIFY_LINES_WITH_MANUAL_BREAK) != sal_True );
    }
	return nRet;
}

// -----------------------------------------------------------------------

void SwCompatibilityOptPage::WriteOptions()
{
	m_aConfigItem.Clear();
    for ( vector< CompatibilityItem >::const_iterator pItem = m_pImpl->m_aList.begin();
	sal_Bool bModified = sal_False;
	if ( m_pWrtShell )
	{
		sal_uLong nSavedOptions = m_nSavedOptions;
		sal_uLong nCount = m_aOptionsLB.GetEntryCount();
		DBG_ASSERT( nCount <= 32, "SwCompatibilityOptPage::Reset(): entry overflow" );

		bool bSetParaSpaceMax = false;

		for ( sal_uInt16 i = 0; i < nCount; ++i )
		{
			CompatibilityOptions nOption = static_cast< CompatibilityOptions >(i);
			sal_Bool bChecked = m_aOptionsLB.IsChecked(i);
			sal_Bool bSavedChecked = ( ( nSavedOptions & 0x00000001 ) == 0x00000001 );
			if ( bChecked != bSavedChecked )
			{
				if ( COPT_USE_PRINTERDEVICE == nOption )
				{
                    m_pWrtShell->SetUseVirDev( !bChecked );
					bModified = sal_True;
				}
				else if ( ( COPT_ADD_SPACING == nOption || COPT_ADD_SPACING_AT_PAGES == nOption ) && !bSetParaSpaceMax )
					bSetParaSpaceMax = true;
				else if ( COPT_USE_OUR_TABSTOPS == nOption )
				{
		            m_pWrtShell->SetTabCompat( !bChecked );
					bModified = sal_True;
				}
				else if ( COPT_NO_EXTLEADING == nOption )
				{
		            m_pWrtShell->SetAddExtLeading( !bChecked );
					bModified = sal_True;
				}
				else if ( COPT_USE_LINESPACING == nOption )
				{
   		            m_pWrtShell->SetUseFormerLineSpacing( bChecked );
					bModified = sal_True;
				}
				else if ( COPT_ADD_TABLESPACING == nOption )
				{
		            m_pWrtShell->SetAddParaSpacingToTableCells( bChecked );
					bModified = sal_True;
				}
				else if ( COPT_ADD_TABLESPACING == nOption )
				{
		            m_pWrtShell->SetAddParaSpacingToTableCells( bChecked );
					bModified = sal_True;
				}
				else if ( COPT_USE_OBJECTPOSITIONING == nOption )
				{
		            m_pWrtShell->SetUseFormerObjectPositioning( bChecked );
					bModified = sal_True;
				}
				else if ( COPT_USE_OUR_TEXTWRAPPING == nOption )
				{
		            m_pWrtShell->SetUseFormerTextWrapping( bChecked );
					bModified = sal_True;
				}
				else if ( COPT_CONSIDER_WRAPPINGSTYLE == nOption )
				{
		            m_pWrtShell->SetConsiderWrapOnObjPos( bChecked );
					bModified = sal_True;
				}
                else if ( COPT_EXPAND_WORDSPACE == nOption )
                {
                    m_pWrtShell->SetDoNotJustifyLinesWithManualBreak( !bChecked );
                    bModified = sal_True;
                }
			}

			nSavedOptions = nSavedOptions >> 1;
		}

		if ( bSetParaSpaceMax )
		{
            m_pWrtShell->SetParaSpaceMax( m_aOptionsLB.IsChecked( (sal_uInt16)COPT_ADD_SPACING ) );
            m_pWrtShell->SetParaSpaceMaxAtPages( m_aOptionsLB.IsChecked( (sal_uInt16)COPT_ADD_SPACING_AT_PAGES ) );
            bModified = sal_True;
		}
	}

	if ( bModified )
		WriteOptions();

	return bModified;
	m_aOptionsLB.SelectEntryPos( 0 );

	sal_uLong nOptions = GetDocumentOptions();
	SetCurrentOptions( nOptions );
	m_nSavedOptions = nOptions;
}
